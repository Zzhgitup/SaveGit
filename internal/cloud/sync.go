package cloud

import (
	"context"
	"crypto/rand"
	"crypto/sha1" // Git's blob identifier, separate from SaveGit's SHA-256 check.
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"

	"github.com/Zzhgitup/SaveGit/internal/vault"
)

var errInvalid = errors.New("云端快照不完整或校验失败，已停止同步")

// Sync merges the local and remote snapshot sets without removing anything.
// No absolute machine paths, settings or credentials enter the Git tree.
func Sync(ctx context.Context, root, repo, token string) ([]string, error) {
	g, err := newGitHub("https://api.github.com", repo, token)
	if err != nil {
		return nil, err
	}
	return g.sync(ctx, root)
}

func (g *github) sync(ctx context.Context, root string) ([]string, error) {
	local, err := vault.List(root)
	if err != nil {
		return nil, err
	}
	for _, s := range local {
		for _, f := range s.Files {
			if f.Size > maxFile {
				return nil, errors.New("存在超过 100 MiB 的单个存档文件，已保留本地备份，无法上传至 GitHub")
			}
		}
	}
	r, err := g.inspect(ctx, len(local) > 0)
	if err != nil {
		return nil, err
	}
	if err = os.MkdirAll(root, 0700); err != nil {
		return nil, err
	}
	store, err := os.OpenRoot(root)
	if err != nil {
		return nil, err
	}
	defer store.Close()

	known := make(map[string]bool)
	var items []item
	for _, s := range local {
		path := snapshots + s.ID + ".json"
		known[path] = true
		body, _ := json.Marshal(s) // Already validated by vault.List.
		if remote, ok := r.files[path]; ok {
			if remote.SHA != blobID(body) {
				return nil, errors.New("同名快照与云端内容不同，已停止同步")
			}
		} else {
			items = append(items, item{Type: "blob", Mode: "100644", Path: path, Content: string(body)})
		}
	}

	// Pull first. Verify all objects before making a new snapshot visible.
	checked := map[string]int64{}
	var ids []string
	for path, it := range r.files {
		if !snapPath.MatchString(path) || known[path] {
			continue
		}
		body, err := g.download(ctx, it)
		if err != nil {
			return nil, err
		}
		var s vault.Snapshot
		if json.Unmarshal(body, &s) != nil || vault.Validate(s) != nil || snapshots+s.ID+".json" != path {
			return nil, errInvalid
		}
		canonical, _ := json.Marshal(s)
		if blobID(canonical) != it.SHA {
			return nil, errInvalid
		}
		for _, f := range s.Files {
			remote, ok := r.files[objects+f.Hash]
			if !ok || remote.Size != f.Size {
				return nil, errInvalid
			}
			if _, ok := checked[f.Hash]; ok {
				continue
			}
			if _, err := g.object(ctx, store, f, remote); err != nil {
				return nil, err
			}
			checked[f.Hash] = f.Size
		}
		if err = vault.Import(root, s); err != nil {
			return nil, err
		}
		ids = append(ids, s.ID)
	}
	// Push only the objects absent on the remote. A content hash reused by
	// several snapshots costs one request, and old snapshots remain immutable.
	for _, s := range local {
		for _, f := range s.Files {
			if size, ok := checked[f.Hash]; ok {
				if size != f.Size {
					return nil, errInvalid
				}
				continue
			}
			path := objects + f.Hash
			remote, exists := r.files[path]
			body, err := g.object(ctx, store, f, remote)
			if err != nil {
				return nil, err
			}
			if !exists {
				var blob struct{ SHA string }
				data := map[string]any{"encoding": "base64", "content": body}
				if err = g.api(ctx, "POST", "/git/blobs", data, &blob); err != nil {
					return nil, err
				}
				if blob.SHA != blobID(body) {
					return nil, errInvalid
				}
				items = append(items, item{Type: "blob", Mode: "100644", Path: path, SHA: blob.SHA})
			}
			checked[f.Hash] = f.Size
		}
		ids = append(ids, s.ID)
	}
	if err = g.publish(ctx, r, items); err != nil {
		return nil, err
	}
	sort.Strings(ids)
	return ids, nil
}

func blobID(body []byte) string {
	h := sha1.New()
	fmt.Fprintf(h, "blob %d%c", len(body), 0)
	h.Write(body)
	return hex.EncodeToString(h.Sum(nil))
}

func (g *github) download(ctx context.Context, it item) ([]byte, error) {
	r, err := g.request(ctx, "GET", "/git/blobs/"+it.SHA, nil, true)
	if err != nil {
		return nil, err
	}
	defer r.Close()
	body, err := io.ReadAll(io.LimitReader(r, it.Size+1))
	if err != nil || int64(len(body)) != it.Size || blobID(body) != it.SHA {
		return nil, errInvalid
	}
	return body, nil
}

// object only deals with validated vault hashes. os.Root also confines local
// reads and writes if a vault subdirectory has been replaced by a symlink.
func (g *github) object(ctx context.Context, store *os.Root, f vault.File, remote item) ([]byte, error) {
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	path := vault.ObjectPath("", f.Hash)
	info, err := store.Lstat(path)
	var body []byte
	missing := os.IsNotExist(err)
	switch {
	case missing && remote.SHA != "":
		body, err = g.download(ctx, remote)
	case err != nil:
		return nil, errors.New("无法读取本地备份对象")
	case !info.Mode().IsRegular() || info.Size() != f.Size:
		return nil, errors.New("本地对象不是普通文件或大小不符")
	default:
		file, openErr := store.Open(path)
		if openErr != nil {
			return nil, openErr
		}
		body, err = io.ReadAll(io.LimitReader(file, f.Size+1))
		file.Close()
	}
	if err != nil {
		return nil, err
	}
	if int64(len(body)) != f.Size || fmt.Sprintf("%x", sha256.Sum256(body)) != f.Hash {
		return nil, errors.New("备份文件校验失败，已停止同步")
	}
	if remote.SHA != "" && (remote.Size != f.Size || remote.SHA != blobID(body)) {
		return nil, errInvalid
	}
	if missing {
		dir := filepath.Dir(path)
		if err = store.MkdirAll(dir, 0700); err != nil {
			return nil, err
		}
		var id [16]byte
		rand.Read(id[:])
		tmp := filepath.Join(dir, hex.EncodeToString(id[:])+".part")
		out, err := store.OpenFile(tmp, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if err != nil {
			return nil, err
		}
		defer store.Remove(tmp)
		_, err = out.Write(body)
		if err == nil {
			err = out.Sync()
		}
		closeErr := out.Close()
		if err != nil {
			return nil, err
		}
		if closeErr != nil {
			return nil, closeErr
		}
		if err = store.Rename(tmp, path); err != nil {
			return nil, err
		}
	}
	return body, nil
}
