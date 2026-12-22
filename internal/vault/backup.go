package vault

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strings"
	"time"
)

// Reject overlapping locations even when an ancestor is a junction.
func gameRoot(root, dir string) (*os.Root, error) {
	if !filepath.IsAbs(dir) || !filepath.IsAbs(root) {
		return nil, errors.New("请选择绝对路径")
	}
	dir = filepath.Clean(dir)
	info, err := os.Lstat(dir)
	if err != nil {
		return nil, err
	}
	if !info.IsDir() || filepath.Dir(dir) == dir {
		return nil, errors.New("请选择游戏的存档文件夹，不能使用链接或磁盘根目录")
	}
	inside := func(a, b string) bool {
		rel, err := filepath.Rel(a, b)
		return err == nil && filepath.IsLocal(rel)
	}
	if inside(root, dir) || inside(dir, root) {
		return nil, errors.New("存档目录和 SaveGit 数据目录不能重叠")
	}
	if err := os.MkdirAll(root, 0700); err != nil {
		return nil, err
	}
	data, err := filepath.EvalSymlinks(root)
	if err != nil {
		return nil, err
	}
	save, err := filepath.EvalSymlinks(dir)
	if err != nil {
		return nil, err
	}
	if inside(data, save) || inside(save, data) {
		return nil, errors.New("存档目录和 SaveGit 数据目录不能重叠")
	}
	return os.OpenRoot(save)
}

type entry struct {
	name string
	info fs.FileInfo
}

func scan(dir *os.Root) ([]entry, error) {
	var found []entry
	err := fs.WalkDir(dir.FS(), ".", func(name string, d fs.DirEntry, err error) error {
		if err != nil || name == "." {
			return err
		}
		if strings.HasPrefix(name, stagePrefix) {
			return fmt.Errorf("检测到未完成的恢复，请先检查 %q 中的原始文件", name)
		}
		if !validPath(name) {
			return fmt.Errorf("路径不安全或包含程序文件，请仅选择存档子目录：%q", name)
		}
		if d.IsDir() {
			return nil
		}
		info, err := dir.Lstat(name)
		if err != nil {
			return err
		}
		if !info.Mode().IsRegular() {
			return fmt.Errorf("无法备份链接或特殊文件：%q", name)
		}
		if len(found) >= maxFiles {
			return errors.New("文件超过 20,000 个，请缩小存档目录范围")
		}
		found = append(found, entry{name, info})
		return nil
	})
	return found, err
}

func Inspect(root, dir string) (count int, size int64, err error) {
	src, err := gameRoot(root, dir)
	if err != nil {
		return 0, 0, err
	}
	defer src.Close()
	files, err := scan(src)
	if err != nil {
		return 0, 0, err
	}
	for _, f := range files {
		size += f.info.Size()
	}
	return len(files), size, nil
}

// writeFile never truncates an existing file. The caller owns the containing
// staging directory or a unique temporary filename.
func writeFile(dir *os.Root, name string, write func(io.Writer) error) error {
	out, err := dir.OpenFile(name, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
	if err != nil {
		return err
	}
	if err = write(out); err == nil {
		err = out.Sync()
	}
	return errors.Join(err, out.Close())
}

func writeAndRename(dir *os.Root, tmp, dest string, write func(io.Writer) error) error {
	if err := writeFile(dir, tmp, write); err != nil {
		return err
	}
	return dir.Rename(tmp, dest)
}

// copyChecked validates every object while streaming to disk or io.Discard.
func copyChecked(store *os.Root, f File, dest io.Writer) error {
	name := object(f.Hash)
	for p := name; p != "."; p = path.Dir(p) {
		info, err := store.Lstat(p)
		if err != nil {
			return err
		}
		if p == name && (!info.Mode().IsRegular() || info.Size() != f.Size) || p != name && !info.IsDir() {
			return fmt.Errorf("对象类型或大小异常：%q", f.Path)
		}
	}
	in, err := store.Open(name)
	if err != nil {
		return err
	}
	defer in.Close()
	sum := sha256.New()
	n, err := io.Copy(io.MultiWriter(sum, dest), in)
	if err != nil {
		return err
	}
	if n != f.Size || hex.EncodeToString(sum.Sum(nil)) != f.Hash {
		return fmt.Errorf("存档文件校验未通过：%q", f.Path)
	}
	return nil
}

func Verify(root string, s Snapshot) error {
	if err := Validate(s); err != nil {
		return err
	}
	store, err := os.OpenRoot(root)
	if err != nil {
		return err
	}
	defer store.Close()
	for _, f := range s.Files {
		if err := copyChecked(store, f, io.Discard); err != nil {
			return err
		}
	}
	return nil
}

func capture(src, store *os.Root, e entry) (File, error) {
	f := File{Path: e.name, Size: e.info.Size()}
	in, err := src.Open(e.name)
	if err != nil {
		return f, err
	}
	defer in.Close()
	tmp := "objects/" + newID() + ".part"
	defer store.Remove(tmp)
	sum := sha256.New()
	err = writeFile(store, tmp, func(out io.Writer) error {
		n, err := io.Copy(io.MultiWriter(out, sum), in)
		if err == nil && n != f.Size {
			return errors.New("存档写入中，请退出游戏后重试")
		}
		return err
	})
	if err != nil {
		return f, err
	}
	f.Hash = hex.EncodeToString(sum.Sum(nil))
	name := object(f.Hash)
	if _, err := store.Lstat(name); err == nil {
		return f, copyChecked(store, f, io.Discard)
	} else if !errors.Is(err, fs.ErrNotExist) {
		return f, err
	}
	if err := store.MkdirAll(path.Dir(name), 0700); err != nil {
		return f, err
	}
	return f, store.Rename(tmp, name)
}

func unchanged(a, b entry) bool {
	return a.name == b.name && a.info.Size() == b.info.Size() && a.info.ModTime().Equal(b.info.ModTime()) && os.SameFile(a.info, b.info)
}

func backup(store, src *os.Root, files []entry, gameID, name, note string) (Snapshot, error) {
	if len(files) == 0 {
		return Snapshot{}, errors.New("存档文件夹为空，已跳过备份")
	}
	if err := store.MkdirAll("objects", 0700); err != nil {
		return Snapshot{}, err
	}
	s := Snapshot{ID: newID(), GameID: gameID, Name: name, Note: note, CreatedAt: time.Now().UTC().Format(time.RFC3339Nano)}
	if err := validMetadata(s); err != nil {
		return Snapshot{}, err
	}
	for _, e := range files {
		f, err := capture(src, store, e)
		if err != nil {
			return Snapshot{}, err
		}
		s.Files = append(s.Files, f)
		s.Size += f.Size
	}
	again, err := scan(src)
	if err != nil {
		return Snapshot{}, err
	}
	if !slices.EqualFunc(files, again, unchanged) {
		return Snapshot{}, errors.New("备份期间存档发生变化，请退出游戏后重试")
	}
	if err := publish(store, s); err != nil {
		return Snapshot{}, err
	}
	return s, nil
}

func Backup(root, gameID, name, dir, note string) (Snapshot, error) {
	writes.Lock()
	defer writes.Unlock()
	src, err := gameRoot(root, dir)
	if err != nil {
		return Snapshot{}, err
	}
	defer src.Close()
	store, err := os.OpenRoot(root)
	if err != nil {
		return Snapshot{}, err
	}
	defer store.Close()
	files, err := scan(src)
	if err != nil {
		return Snapshot{}, err
	}
	return backup(store, src, files, gameID, name, note)
}
