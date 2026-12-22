package cloud

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/Zzhgitup/SaveGit/internal/vault"
)

const testToken = "test-credential"

type fixture struct {
	files                       map[string]item
	blobs                       map[string][]byte
	public, conflict, truncated bool
	updates, uploads, writes    int
}

// Minimal Git database. Staged entries do not become visible until a
// successful compare-and-advance of the branch.
func fixtureClient(t *testing.T, f *fixture) *github {
	t.Helper()
	f.blobs = map[string][]byte{}
	head, tree, commit := strings.Repeat("1", 40), strings.Repeat("2", 40), strings.Repeat("3", 40)
	var pending struct {
		Tree []item
		Base string `json:"base_tree"`
	}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "Bearer "+testToken {
			t.Error("missing auth")
		}
		path := strings.TrimPrefix(r.URL.Path, "/repos/user/saves")
		if r.Method != "GET" {
			f.writes++
		}
		send := func(v any) {
			if err := json.NewEncoder(w).Encode(v); err != nil {
				t.Error(err)
			}
		}
		switch r.Method + " " + path {
		case "GET ":
			fmt.Fprintf(w, `{"private":%t,"default_branch":"main"}`, !f.public)
		case "GET /branches":
			fmt.Fprint(w, "[]")
		case "GET /git/ref/heads/main":
			if f.files == nil {
				http.Error(w, "empty", 409)
				return
			}
			fmt.Fprintf(w, `{"object":{"sha":"%s"}}`, head)
		case "PUT /contents/README.md":
			if f.files != nil {
				t.Error("wrote README in nonempty repo")
			}
			f.files = map[string]item{"README.md": {Path: "README.md", Mode: "100644", Type: "blob", SHA: tree}}
			send(struct{}{})
		case "GET /git/commits/" + head:
			fmt.Fprintf(w, `{"tree":{"sha":"%s"}}`, tree)
		case "GET /git/trees/" + tree:
			if r.URL.Query().Get("recursive") != "1" {
				t.Error("non-recursive fetch")
			}
			items := []item{}
			for _, it := range f.files {
				items = append(items, it)
			}
			send(map[string]any{"tree": items, "truncated": f.truncated})
		case "POST /git/blobs":
			var b struct {
				Encoding string
				Content  []byte
			}
			if json.NewDecoder(r.Body).Decode(&b) != nil || b.Encoding != "base64" {
				t.Error("bad blob upload")
			}
			hash := blobID(b.Content)
			f.blobs[hash] = b.Content
			f.uploads++
			send(map[string]string{"sha": hash})
		case "POST /git/trees":
			pending.Tree = nil
			if json.NewDecoder(r.Body).Decode(&pending) != nil || pending.Base != tree {
				t.Error("not extending base tree")
			}
			send(map[string]string{"sha": tree})
		case "POST /git/commits":
			var data struct {
				Tree    string
				Parents []string
			}
			if json.NewDecoder(r.Body).Decode(&data) != nil || !slices.Equal(data.Parents, []string{head}) || data.Tree != tree {
				t.Error("wrong parents or tree")
			}
			send(map[string]string{"sha": commit})
		case "PATCH /git/refs/heads/main":
			var ref struct {
				Force bool
				SHA   string
			}
			if json.NewDecoder(r.Body).Decode(&ref) != nil || ref.Force || ref.SHA != commit {
				t.Error("unexpected ref update")
			}
			if f.conflict {
				http.Error(w, "conflict", 422)
				return
			}
			for _, it := range pending.Tree {
				if it.Content != "" {
					body := []byte(it.Content)
					it.SHA = blobID(body)
					f.blobs[it.SHA] = body
					it.Content = ""
				}
				it.Size = int64(len(f.blobs[it.SHA]))
				f.files[it.Path] = it
			}
			f.updates++
			head = commit
			fmt.Fprintf(w, `{"object":{"sha":"%s"}}`, commit)
		default:
			if r.Method == "GET" && strings.HasPrefix(path, "/git/blobs/") && r.Header.Get("Accept") == "application/vnd.github.raw+json" {
				_, _ = w.Write(f.blobs[strings.TrimPrefix(path, "/git/blobs/")])
				return
			}
			t.Errorf("unexpected %s %s", r.Method, path)
			http.Error(w, "unexpected", 400)
		}
	}))
	t.Cleanup(srv.Close)
	g, err := newGitHub(srv.URL, "user/saves", testToken)
	if err != nil {
		t.Fatal(err)
	}
	return g
}

func backup(t *testing.T, root, content string) vault.Snapshot {
	t.Helper()
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, "slot.sav"), []byte(content), 0600); err != nil {
		t.Fatal(err)
	}
	s, err := vault.Backup(root, strings.Repeat("a", 32), "游戏", dir, "章节 <一>")
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func TestSyncBackupDedupFreshMachine(t *testing.T) {
	f := &fixture{}
	g := fixtureClient(t, f)
	first := t.TempDir()
	s := backup(t, first, "one\x00\xff")
	backup(t, first, "one\x00\xff")
	ids, err := g.sync(t.Context(), first)
	if err != nil || len(ids) != 2 || f.updates != 1 || f.uploads != 1 {
		t.Fatalf("sync %v, %d ids, %d updates, %d uploads", err, len(ids), f.updates, f.uploads)
	}
	for _, body := range f.blobs {
		if strings.Contains(string(body), first) || strings.Contains(string(body), testToken) {
			t.Fatal("local data leaked")
		}
	}
	second := t.TempDir()
	got, err := g.sync(t.Context(), second)
	if err != nil || !slices.Equal(ids, got) || f.updates != 1 {
		t.Fatalf("fresh import %v %v", got, err)
	}
	if err = vault.Verify(second, s); err != nil {
		t.Fatal(err)
	}
	if local, err := vault.List(second); err != nil || len(local) != 2 {
		t.Fatalf("snapshots %v %v", local, err)
	}
	restored := t.TempDir()
	if err := vault.Restore(second, s, restored); err != nil {
		t.Fatal(err)
	}
	if contents, err := os.ReadFile(filepath.Join(restored, "slot.sav")); err != nil || string(contents) != "one\x00\xff" {
		t.Fatalf("restored binary mismatch: %x %v", contents, err)
	}
	backup(t, second, "two")
	if got, err = g.sync(t.Context(), second); err != nil || len(got) != 3 || f.uploads != 2 {
		t.Fatalf("incremental push %v %v", got, err)
	}
	if got, err = g.sync(t.Context(), first); err != nil || len(got) != 3 || f.updates != 2 {
		t.Fatalf("incremental pull %v %v", got, err)
	}
}

func TestRejectUnsafeRepositories(t *testing.T) {
	for _, f := range []*fixture{
		{public: true},
		{files: map[string]item{"code": {Path: "main.go", SHA: strings.Repeat("1", 40), Mode: "100644", Type: "blob"}}},
		{files: map[string]item{}, truncated: true},
	} {
		g := fixtureClient(t, f)
		root := t.TempDir()
		backup(t, root, "data")
		if _, err := g.sync(t.Context(), root); err == nil || f.writes != 0 {
			t.Fatalf("unsafe target %v, writes=%d", err, f.writes)
		}
	}
	for _, name := range []string{"a/../b", "a/%2f", "a/b?c", "a/.."} {
		if _, err := Sync(t.Context(), t.TempDir(), name, testToken); err == nil {
			t.Fatalf("accepted %q", name)
		}
	}
}

func TestConflictAndCorruption(t *testing.T) {
	f := &fixture{conflict: true}
	g := fixtureClient(t, f)
	root := t.TempDir()
	s := backup(t, root, "abc")
	if ids, err := g.sync(t.Context(), root); !errors.Is(err, errConflict) || len(ids) != 0 || f.updates != 0 {
		t.Fatalf("conflict %v %v", ids, err)
	}
	f.conflict = false
	if _, err := g.sync(t.Context(), root); err != nil {
		t.Fatal(err)
	}
	f.blobs[blobID([]byte("abc"))] = []byte("bad")
	newRoot := t.TempDir()
	if _, err := g.sync(t.Context(), newRoot); err == nil {
		t.Fatal("accepted corrupt blob")
	}
	if got, err := vault.List(newRoot); err != nil || len(got) != 0 {
		t.Fatal("published a broken snapshot")
	}
	if err := vault.Verify(root, s); err != nil {
		t.Fatal(err)
	}
}

func TestNoCredentialForwarding(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/other" {
			t.Error("followed redirect")
		}
		w.Header().Set("Location", "/other")
		http.Error(w, testToken, 307)
	}))
	defer srv.Close()
	g, err := newGitHub(srv.URL, "user/saves", testToken)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := g.sync(t.Context(), t.TempDir()); err == nil || strings.Contains(err.Error(), testToken) {
		t.Fatalf("unsafe error %v", err)
	}
}
