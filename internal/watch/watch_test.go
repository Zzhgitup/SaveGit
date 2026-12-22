package watch

import (
	"errors"
	"path/filepath"
	"slices"
	"testing"
	"time"
)

func TestTracker(t *testing.T) {
	var tracker Tracker
	poll := func(seconds int, status map[string]bool, want ...string) {
		t.Helper()
		got := tracker.Update(time.Unix(int64(seconds), 0), status)
		if !slices.Equal(got, want) {
			t.Fatalf("poll at %ds: got %v, want %v", seconds, got, want)
		}
	}
	idle := map[string]bool{"a": false, "b": false}
	poll(0, idle)
	poll(10, idle)
	poll(11, map[string]bool{"a": true, "b": true, "removed": true})
	poll(13, map[string]bool{"a": false, "b": false, "removed": false})
	poll(17, map[string]bool{"a": true, "b": false})
	poll(18, idle, "b")
	poll(22, idle)
	poll(25, idle, "a")
	poll(30, idle)
	poll(31, map[string]bool{"a": true, "b": true})
	poll(32, idle)
	poll(37, idle, "a", "b")
	poll(42, idle)
}

func TestMatcher(t *testing.T) {
	a := filepath.Join("游戏", "Game.exe")
	b := filepath.Join("second", "game.exe")
	m := newMatcher([]string{a, b, "", "other.exe"})
	m.observe("ignored.exe", 1, func(uint32) (string, error) {
		t.Fatal("unrelated processes should never be opened")
		return "", nil
	})
	m.observe("GAME.EXE", 2, func(uint32) (string, error) {
		return filepath.Join("游戏", "GAME.exe"), nil
	})
	m.observe("game.exe", 3, func(uint32) (string, error) {
		return filepath.Join("third", "game.exe"), nil
	})
	if len(m.status) != 3 || !m.status[a] || m.status[b] || m.status["other.exe"] {
		t.Fatalf("expected only the first path to match: %v", m.status)
	}
	m.observe("game.exe", 4, func(uint32) (string, error) {
		return "", errors.New("access denied")
	})
	if !m.status[a] || !m.status[b] || m.status["other.exe"] {
		t.Fatalf("inaccessible candidate should prevent restore: %v", m.status)
	}
}

func TestNoPaths(t *testing.T) {
	got, err := Running([]string{""})
	if err != nil || len(got) != 0 {
		t.Fatalf("got (%v, %v), want empty status", got, err)
	}
}
