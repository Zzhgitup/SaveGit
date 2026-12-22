// Package watch monitors the configured game executables, not their launchers.
package watch

import (
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// Tracker records games seen running and a grace period for pending exits.
// Its zero value is ready for use by a single polling loop.
type Tracker struct {
	// A zero deadline means the process is running.
	deadlines map[string]time.Time
}

// Update accepts one complete, successful poll. It reports an exit once,
// only after the game has remained absent for at least five seconds.
// Omitted paths are forgotten, so removing a game cannot trigger a backup.
func (t *Tracker) Update(now time.Time, status map[string]bool) []string {
	next := make(map[string]time.Time)
	var exited []string
	for path, running := range status {
		deadline, tracked := t.deadlines[path]
		switch {
		case running:
			next[path] = time.Time{}
		case !tracked:
			continue
		case deadline.IsZero():
			next[path] = now.Add(5 * time.Second)
		case now.Before(deadline):
			next[path] = deadline
		default:
			exited = append(exited, path)
		}
	}
	t.deadlines = next
	sort.Strings(exited)
	return exited
}

// A process name is only a prefilter. Different installations can have
// identical executable names, so compare the full path whenever possible.
type matcher struct {
	candidates map[string][]string
	status     map[string]bool
}

func newMatcher(paths []string) matcher {
	m := matcher{make(map[string][]string), make(map[string]bool)}
	for _, path := range paths {
		if path == "" {
			continue
		}
		key := strings.ToLower(filepath.Base(path))
		m.candidates[key] = append(m.candidates[key], path)
		m.status[path] = false
	}
	return m
}

func (m matcher) observe(name string, pid uint32, query func(uint32) (string, error)) {
	paths := m.candidates[strings.ToLower(name)]
	if len(paths) == 0 {
		return
	}
	image, err := query(pid)
	for _, path := range paths {
		// Treat an inaccessible same-name process as running. Never restore
		// over a game just because it runs at a higher integrity level.
		if err != nil || image == "" || strings.EqualFold(filepath.Clean(path), filepath.Clean(image)) {
			m.status[path] = true
		}
	}
}
