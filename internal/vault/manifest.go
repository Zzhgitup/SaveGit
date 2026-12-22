// Package vault stores immutable, content-addressed snapshots. Relative paths in
// manifests use slash separators, including on Windows. All manifests are
// treated as untrusted, whether read from disk or fetched from the cloud.
package vault

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"math"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"time"
	"unicode/utf8"
)

const (
	maxFiles    = 20_000
	maxManifest = 8 << 20
	stagePrefix = ".savegit-restore-"
)

// Serialize mutations from manual actions and process watchers.
var writes sync.Mutex

type File struct {
	Path string `json:"path"`
	Hash string `json:"hash"`
	Size int64  `json:"size"`
}

type Snapshot struct {
	ID        string `json:"id"`
	GameID    string `json:"gameId"`
	Name      string `json:"name"`
	CreatedAt string `json:"createdAt"`
	Note      string `json:"note"`
	Files     []File `json:"files"`
	Size      int64  `json:"size"`
}

func newID() string {
	var b [16]byte
	rand.Read(b[:])
	return hex.EncodeToString(b[:])
}

func hexID(s string, n int) bool {
	if len(s) != n || s != strings.ToLower(s) {
		return false
	}
	_, err := hex.DecodeString(s)
	return err == nil
}

func object(hash string) string {
	return "objects/" + hash[:2] + "/" + hash
}

// ObjectPath is intended for transferring validated SHA-256 objects.
func ObjectPath(root, hash string) string {
	if !hexID(hash, 64) {
		return ""
	}
	return filepath.Join(root, object(hash))
}

func validPath(p string) bool {
	if !fs.ValidPath(p) || p == "." || len(p) > 4096 || strings.Count(p, "/") > 64 ||
		strings.ContainsAny(p, `\:*?"<>|`) || strings.IndexFunc(p, func(r rune) bool { return r < 32 }) != -1 {
		return false
	}
	for part := range strings.SplitSeq(strings.ToLower(p), "/") {
		if strings.HasSuffix(part, ".") || strings.HasSuffix(part, " ") || strings.HasPrefix(part, stagePrefix) {
			return false
		}
		switch part {
		case ".git", ".ssh", ".aws", ".gnupg", ".env", "id_rsa", "id_ed25519":
			return false
		}
		stem, _, _ := strings.Cut(part, ".")
		switch strings.TrimRight(stem, " ") {
		case "con", "prn", "aux", "nul", "conin$", "conout$", "clock$":
			return false
		}
		if strings.HasPrefix(stem, "com") || strings.HasPrefix(stem, "lpt") {
			switch strings.TrimRight(stem[3:], " ") {
			case "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³":
				return false
			}
		}
	}
	switch strings.ToLower(path.Ext(p)) {
	case ".exe", ".dll", ".bat", ".cmd", ".com", ".scr", ".msi", ".ps1", ".vbs", ".hta", ".lnk", ".url", ".pif", ".reg", ".pem", ".key":
		return false
	}
	return true
}

func validMetadata(s Snapshot) error {
	_, err := time.Parse(time.RFC3339Nano, s.CreatedAt)
	if err != nil || !strings.HasSuffix(s.CreatedAt, "Z") ||
		!hexID(s.ID, 32) || !hexID(s.GameID, 32) || strings.TrimSpace(s.Name) == "" ||
		len(s.Name) > 512 || len(s.Note) > 1024 || !utf8.ValidString(s.Name) || !utf8.ValidString(s.Note) {
		return errors.New("快照信息无效，请检查游戏名和备注")
	}
	return nil
}

func Validate(s Snapshot) error {
	if err := validMetadata(s); err != nil {
		return err
	}
	if len(s.Files) == 0 || len(s.Files) > maxFiles {
		return errors.New("快照文件数量无效")
	}
	data, err := json.Marshal(s)
	if err != nil || len(data) > maxManifest {
		return errors.New("快照清单超过 8 MiB")
	}
	// Track directories as well as leaves to reject a/b alongside a or A/B.
	seen := map[string]string{}
	var total int64
	for _, f := range s.Files {
		if !validPath(f.Path) || !hexID(f.Hash, 64) || f.Size < 0 || f.Size > math.MaxInt64-total {
			return fmt.Errorf("快照文件信息无效或路径不安全：%q", f.Path)
		}
		total += f.Size
		for p := f.Path; p != "."; p = path.Dir(p) {
			key := strings.ToLower(p)
			if prev, ok := seen[key]; ok {
				if p == f.Path || prev != p+"/" {
					return fmt.Errorf("快照路径冲突：%q", f.Path)
				}
				break
			}
			if p == f.Path {
				seen[key] = p
			} else {
				seen[key] = p + "/"
			}
		}
	}
	if total != s.Size {
		return errors.New("快照总大小不匹配")
	}
	return nil
}

func readManifest(store *os.Root, name string) (Snapshot, error) {
	var s Snapshot
	in, err := store.Open("snapshots/" + name)
	if err != nil {
		return s, err
	}
	defer in.Close()
	b, err := io.ReadAll(io.LimitReader(in, maxManifest+1))
	if err != nil {
		return s, err
	}
	if len(b) > maxManifest || !utf8.Valid(b) || json.Unmarshal(b, &s) != nil || s.ID+".json" != name {
		return s, fmt.Errorf("快照清单损坏：%q", name)
	}
	return s, Validate(s)
}

func List(root string) ([]Snapshot, error) {
	all := []Snapshot{}
	store, err := os.OpenRoot(root)
	if errors.Is(err, fs.ErrNotExist) {
		return all, nil
	}
	if err != nil {
		return nil, err
	}
	defer store.Close()
	entries, err := fs.ReadDir(store.FS(), "snapshots")
	if errors.Is(err, fs.ErrNotExist) {
		return all, nil
	}
	if err != nil {
		return nil, err
	}
	for _, e := range entries {
		if !strings.HasSuffix(e.Name(), ".json") {
			continue
		}
		if !e.Type().IsRegular() {
			return nil, errors.New("快照清单必须是普通文件")
		}
		s, err := readManifest(store, e.Name())
		if err != nil {
			return nil, err
		}
		all = append(all, s)
	}
	slices.SortStableFunc(all, func(a, b Snapshot) int {
		x, _ := time.Parse(time.RFC3339Nano, a.CreatedAt)
		y, _ := time.Parse(time.RFC3339Nano, b.CreatedAt)
		return y.Compare(x)
	})
	return all, nil
}

// publish is the commit point. Any earlier failure leaves no visible snapshot.
func publish(store *os.Root, s Snapshot) error {
	if err := Validate(s); err != nil {
		return err
	}
	if err := store.MkdirAll("snapshots", 0700); err != nil {
		return err
	}
	name := s.ID + ".json"
	if _, err := store.Lstat("snapshots/" + name); !errors.Is(err, fs.ErrNotExist) {
		if err != nil {
			return err
		}
		existing, err := readManifest(store, name)
		if err != nil {
			return err
		}
		if !sameSnapshot(existing, s) {
			return errors.New("同名快照与已有内容不一致")
		}
		return nil
	}
	tmp := "snapshots/" + newID() + ".part"
	defer store.Remove(tmp)
	return writeAndRename(store, tmp, "snapshots/"+name, func(out io.Writer) error {
		data, _ := json.Marshal(s)
		_, err := out.Write(data)
		return err
	})
}

func sameSnapshot(a, b Snapshot) bool {
	return a.GameID == b.GameID && a.ID == b.ID && a.Name == b.Name && a.CreatedAt == b.CreatedAt &&
		a.Note == b.Note && a.Size == b.Size && slices.Equal(a.Files, b.Files)
}

// Import commits a remote manifest only after every referenced object has
// arrived and passed verification. Replaying the same snapshot is harmless.
func Import(root string, s Snapshot) error {
	writes.Lock()
	defer writes.Unlock()
	if err := Verify(root, s); err != nil {
		return err
	}
	store, err := os.OpenRoot(root)
	if err != nil {
		return err
	}
	defer store.Close()
	return publish(store, s)
}
