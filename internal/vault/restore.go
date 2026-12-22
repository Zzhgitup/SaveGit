package vault

import (
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path"
	"slices"
)

// Restore replaces only the named files. Other files and empty directories are
// left alone. A safety snapshot is always saved for a non-empty destination.
func Restore(root string, s Snapshot, dir string) error {
	writes.Lock()
	defer writes.Unlock()
	if err := Verify(root, s); err != nil {
		return err
	}
	dest, err := gameRoot(root, dir)
	if err != nil {
		return err
	}
	defer dest.Close()
	store, err := os.OpenRoot(root)
	if err != nil {
		return err
	}
	defer store.Close()
	current, err := scan(dest)
	if err != nil {
		return err
	}
	if len(current) > 0 {
		if _, err := backup(store, dest, current, s.GameID, s.Name, "恢复前自动备份"); err != nil {
			return fmt.Errorf("无法保存恢复前版本，已取消恢复：%w", err)
		}
	}
	// Same-volume staging permits rename even when SaveGit and the save
	// directory are on separate drives. Leftover stages block further writes.
	stage := stagePrefix + newID()
	if err := dest.Mkdir(stage, 0700); err != nil {
		return err
	}
	if err := prepare(store, dest, stage, s); err != nil {
		return errors.Join(err, dest.RemoveAll(stage))
	}
	tx := transaction{dest: dest, stage: stage}
	if err := tx.apply(s, current); err != nil {
		if rollbackErr := tx.rollback(); rollbackErr != nil {
			return fmt.Errorf("恢复失败（%v），回滚不完整，请保留 %s/old 并检查恢复前快照：%w", err, stage, rollbackErr)
		}
		return errors.Join(fmt.Errorf("恢复已撤销：%w", err), dest.RemoveAll(stage))
	}
	if err := dest.RemoveAll(stage); err != nil {
		return fmt.Errorf("已恢复，请手动清理暂存目录 %s：%w", stage, err)
	}
	return nil
}

func prepare(store, dest *os.Root, stage string, s Snapshot) error {
	for _, f := range s.Files {
		tmp := stage + "/new/" + f.Path
		if err := dest.MkdirAll(path.Dir(tmp), 0700); err != nil {
			return err
		}
		if err := writeFile(dest, tmp, func(out io.Writer) error {
			return copyChecked(store, f, out)
		}); err != nil {
			return err
		}
	}
	return nil
}

type transaction struct {
	dest      *os.Root
	stage     string
	mkdirs    []string
	replaced  []string
	installed []string
}

func (tx *transaction) ensureDir(p string) error {
	if p == "." {
		return nil
	}
	if err := tx.ensureDir(path.Dir(p)); err != nil {
		return err
	}
	info, err := tx.dest.Lstat(p)
	if errors.Is(err, fs.ErrNotExist) {
		if err := tx.dest.Mkdir(p, 0700); err != nil {
			return err
		}
		tx.mkdirs = append(tx.mkdirs, p)
		return nil
	}
	if err != nil {
		return err
	}
	if !info.IsDir() {
		return fmt.Errorf("目标路径被占用：%q", p)
	}
	return nil
}

func (tx *transaction) apply(s Snapshot, current []entry) error {
	before := make(map[string]entry, len(current))
	for _, e := range current {
		before[e.name] = e
	}
	for _, f := range s.Files {
		if err := tx.ensureDir(path.Dir(f.Path)); err != nil {
			return err
		}
		prev, existed := before[f.Path]
		info, err := tx.dest.Lstat(f.Path)
		if err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		if (err == nil) != existed || existed && !unchanged(prev, entry{f.Path, info}) {
			return fmt.Errorf("目标文件已更改或存在同名目录：%q", f.Path)
		}
		if existed {
			old := tx.stage + "/old/" + f.Path
			if err := tx.dest.MkdirAll(path.Dir(old), 0700); err != nil {
				return err
			}
			if err := tx.dest.Rename(f.Path, old); err != nil {
				return err
			}
			tx.replaced = append(tx.replaced, f.Path)
		}
		if err := tx.dest.Rename(tx.stage+"/new/"+f.Path, f.Path); err != nil {
			return err
		}
		tx.installed = append(tx.installed, f.Path)
	}
	return nil
}

func (tx *transaction) rollback() error {
	var err error
	for _, p := range slices.Backward(tx.installed) {
		err = errors.Join(err, tx.dest.Remove(p))
	}
	for _, p := range slices.Backward(tx.replaced) {
		err = errors.Join(err, tx.dest.Rename(tx.stage+"/old/"+p, p))
	}
	for _, p := range slices.Backward(tx.mkdirs) {
		err = errors.Join(err, tx.dest.Remove(p))
	}
	return err
}
