package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func check(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}
func TestLibraryLifecycle(t *testing.T) {
	root, dir := t.TempDir(), t.TempDir()
	a, err := loadApp(root)
	check(t, err)
	check(t, os.WriteFile(filepath.Join(dir, "save"), []byte("original"), 0600))
	id, err := a.SaveGame(Game{Name: "Test", Dir: dir})
	check(t, err)
	if _, err := a.SaveGame(Game{Name: "Overlapping", Dir: dir}); err == nil {
		t.Fatal("allowed duplicate game path")
	}
	check(t, a.Backup(id, "First"))
	a, err = loadApp(root)
	check(t, err)
	state, err := a.State()
	check(t, err)
	if len(state.Games) != 1 || len(state.History) != 1 || state.Used != 8 {
		t.Fatal(state)
	}
	s := state.History[0].ID
	check(t, a.Verify(s))
	if err := a.Restore(s, t.TempDir()); err == nil {
		t.Fatal("directory changed after confirmation")
	}
	check(t, a.Detach(id))
	if err := a.Restore(s, dir); err == nil {
		t.Fatal("unbound game restored")
	}
	state, err = a.State()
	check(t, err)
	if len(state.Games) != 1 || state.Games[0].Dir != "" {
		t.Fatal(state)
	}
	nextDir := t.TempDir()
	_, err = a.SaveGame(Game{ID: id, Name: "New path", Dir: nextDir})
	check(t, err)
	check(t, a.Restore(s, nextDir))
	got, err := os.ReadFile(filepath.Join(nextDir, "save"))
	check(t, err)
	if string(got) != "original" {
		t.Fatal("restore mismatch")
	}
}
func TestNoSecretInUI(t *testing.T) {
	a, err := loadApp(t.TempDir())
	check(t, err)
	a.cfg.Protected = []byte("token")
	state, err := a.State()
	check(t, err)
	encoded, err := json.Marshal(state)
	check(t, err)
	if strings.Contains(string(encoded), "Protected") || !strings.Contains(string(encoded), "Games") {
		t.Fatal(string(encoded))
	}
	if a.Sync("user/other", "", false) == nil {
		t.Fatal("reused credentials with another repo")
	}
}
func TestCandidates(t *testing.T) {
	dir := t.TempDir()
	target := filepath.Join(dir, "Star Game", "Saved", "SaveGames")
	check(t, os.MkdirAll(target, 0700))
	check(t, os.MkdirAll(filepath.Join(dir, "Others", "StarGame"), 0700))
	got := candidates("star-game", []string{dir, ""})
	if len(got) != 1 || got[0] != target {
		t.Fatal(got)
	}
	if len(candidates("", []string{dir})) != 0 {
		t.Fatal("empty search")
	}
}
