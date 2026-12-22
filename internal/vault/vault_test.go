package vault

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func put(t *testing.T, dir, file, data string) {
	t.Helper()
	p := filepath.Join(dir, file)
	must(t, os.MkdirAll(filepath.Dir(p), 0700))
	must(t, os.WriteFile(p, []byte(data), 0600))
}

func want(t *testing.T, dir, file, data string) {
	t.Helper()
	b, err := os.ReadFile(filepath.Join(dir, file))
	must(t, err)
	if string(b) != data {
		t.Fatalf("%s got %q, want %q", file, b, data)
	}
}

func snapshot(t *testing.T, root, dir string) Snapshot {
	t.Helper()
	s, err := Backup(root, newID(), "游戏", dir, "剧情选择前")
	must(t, err)
	return s
}

func TestRoundTrip(t *testing.T) {
	root, dir := t.TempDir(), t.TempDir()
	put(t, dir, "进度/01.sav", "hello")
	put(t, dir, "进度/02.sav", "hello")
	count, size, err := Inspect(root, dir)
	must(t, err)
	if count != 2 || size != 10 {
		t.Fatalf("got %d files/%d bytes", count, size)
	}
	s := snapshot(t, root, dir)
	must(t, Verify(root, s))
	if s.Files[0].Hash != s.Files[1].Hash || s.Size != 10 {
		t.Fatal("duplicate content not recognized")
	}
	objects, err := filepath.Glob(filepath.Join(root, "objects", "*", "*"))
	must(t, err)
	if len(objects) != 1 {
		t.Fatal("object count", len(objects))
	}
	put(t, dir, "进度/01.sav", "changed")
	put(t, dir, "settings.ini", "preserve")
	must(t, Restore(root, s, dir))
	want(t, dir, "进度/01.sav", "hello")
	want(t, dir, "settings.ini", "preserve")
	history, err := List(root)
	must(t, err)
	if len(history) != 2 || history[0].ID == s.ID || history[0].GameID != s.GameID || history[0].Note != "恢复前自动备份" {
		t.Fatal(history)
	}
	empty := t.TempDir()
	must(t, Restore(root, history[0], empty))
	want(t, empty, "进度/01.sav", "changed")
	want(t, empty, "进度/02.sav", "hello")
	want(t, empty, "settings.ini", "preserve")
	history, err = List(root)
	must(t, err)
	if len(history) != 2 {
		t.Fatalf("empty destination created extra snapshot: %d", len(history))
	}
}

func TestImportAndDamage(t *testing.T) {
	root, dir, other := t.TempDir(), t.TempDir(), t.TempDir()
	put(t, dir, "state", "value")
	s := snapshot(t, root, dir)
	if Import(other, s) == nil {
		t.Fatal("missing object accepted")
	}
	h := s.Files[0].Hash
	put(t, other, object(h), "value")
	must(t, Import(other, s))
	must(t, Import(other, s))
	s.Note = "substitution"
	if Import(other, s) == nil {
		t.Fatal("replaced existing manifest")
	}
	history, err := List(other)
	must(t, err)
	if len(history) != 1 || history[0].Note == s.Note {
		t.Fatal(history)
	}
	put(t, other, object(h), "wrong")
	put(t, dir, "state", "current")
	if Verify(other, s) == nil || Restore(other, s, dir) == nil {
		t.Fatal("accepted corrupted object")
	}
	want(t, dir, "state", "current")
	put(t, other, "snapshots/"+s.ID+".json", "{")
	if _, err := List(other); err == nil {
		t.Fatal("corrupt manifest accepted")
	}
}

func TestRollback(t *testing.T) {
	root, src, dst := t.TempDir(), t.TempDir(), t.TempDir()
	put(t, src, "a.sav", "incoming")
	put(t, src, "b/second", "incoming")
	put(t, src, "z/last", "incoming")
	put(t, dst, "a.sav", "original")
	put(t, dst, "z", "blocks z/last")
	s := snapshot(t, root, src)
	if err := Restore(root, s, dst); err == nil || !strings.Contains(err.Error(), "已撤销") {
		t.Fatalf("expected rollback, got %v", err)
	}
	want(t, dst, "a.sav", "original")
	want(t, dst, "z", "blocks z/last")
	if _, err := os.Stat(filepath.Join(dst, "b")); !errors.Is(err, os.ErrNotExist) {
		t.Fatal("partial content left behind")
	}
	count, _, err := Inspect(root, dst)
	must(t, err)
	if count != 2 {
		t.Fatal(count)
	}
}

func TestUntrustedManifest(t *testing.T) {
	root, src := t.TempDir(), t.TempDir()
	put(t, src, "slot/a", "save")
	s := snapshot(t, root, src)
	for _, p := range []string{"", ".", "..", "a/../b", "../escape", "/abs", "a//b", "a\\b", "D:/foo", "s:ads", "a/x.", "nul.sav", "aux", "COM2.txt", "lpt1", ".git/config", "test.exe", ".savegit-restore-bad/state"} {
		s.Files[0].Path = p
		if Validate(s) == nil {
			t.Errorf("accepted %q", p)
		}
	}
	s.Files[0].Path = "slot/a"
	s.Files = append(s.Files, s.Files[0])
	s.Size *= 2
	for _, p := range []string{"slot/a", "SLOT/A", "Slot/b", "slot", "slot/a/b"} {
		s.Files[1].Path = p
		if Validate(s) == nil {
			t.Errorf("accepted ambiguous pair slot/a and %q", p)
		}
	}
	s.Files[1].Path = "slot/b"
	must(t, Validate(s))
	s.Files[1].Hash = "../"
	if Validate(s) == nil || ObjectPath(root, s.Files[1].Hash) != "" {
		t.Fatal("accepted malformed hash")
	}
}

func TestRefuseUnsafeSources(t *testing.T) {
	root, src := t.TempDir(), t.TempDir()
	if _, err := Backup(root, newID(), "game", src, ""); err == nil {
		t.Fatal("empty directory was backed up")
	}
	if _, _, err := Inspect(root, root); err == nil {
		t.Fatal("self backup allowed")
	}
	put(t, src, "game.exe", "fake")
	if _, _, err := Inspect(root, src); err == nil {
		t.Fatal("included executable")
	}
	names, err := List(root)
	must(t, err)
	if len(names) != 0 {
		t.Fatal(names)
	}
}

func TestRefuseLinks(t *testing.T) {
	root, src, other := t.TempDir(), t.TempDir(), t.TempDir()
	put(t, src, "slot/a", "save")
	s := snapshot(t, root, src)
	dst := t.TempDir()
	put(t, other, "a", "outside")
	if err := os.Symlink(other, filepath.Join(dst, "slot")); err != nil {
		t.Skip(err)
	}
	if _, err := Backup(root, newID(), "game", dst, ""); err == nil {
		t.Fatal("symlink accepted")
	}
	if err := Restore(root, s, dst); err == nil {
		t.Fatal("symlink target overwritten")
	}
	want(t, other, "a", "outside")
	obj := ObjectPath(root, s.Files[0].Hash)
	must(t, os.Rename(obj, obj+".orig"))
	must(t, os.Symlink(filepath.Base(obj)+".orig", obj))
	if Verify(root, s) == nil {
		t.Fatal("symlink object accepted")
	}
}

func TestInterruptedRestoreAndMutableSources(t *testing.T) {
	root, dir := t.TempDir(), t.TempDir()
	put(t, dir, "slot", "save")
	store, err := os.OpenRoot(root)
	must(t, err)
	defer store.Close()
	src, err := os.OpenRoot(dir)
	must(t, err)
	defer src.Close()
	files, err := scan(src)
	must(t, err)
	put(t, dir, "late", "not in the initial scan")
	if _, err := backup(store, src, files, newID(), "game", ""); err == nil {
		t.Fatal("partial capture published")
	}
	list, err := List(root)
	must(t, err)
	if len(list) > 0 {
		t.Fatal(list)
	}
	put(t, dir, stagePrefix+newID()+"/old/state", "old")
	if _, _, err := Inspect(root, dir); err == nil {
		t.Fatal("failed to protect interrupted restore")
	}
}
