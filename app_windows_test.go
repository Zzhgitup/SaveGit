package main

import (
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestCredentialPersistence(t *testing.T) {
	root := t.TempDir()
	a, err := loadApp(root)
	check(t, err)
	const fake = "sample-for-dpapi-test"
	calls := 0
	a.syncRemote = func(ctx context.Context, root, repo, token string) ([]string, error) {
		calls++
		if token != fake {
			t.Fatal("wrong token")
		}
		return []string{}, nil
	}
	check(t, a.Sync("user/saves", fake, true))
	data, err := os.ReadFile(filepath.Join(root, "library.json"))
	check(t, err)
	if strings.Contains(string(data), fake) {
		t.Fatal("plaintext token")
	}
	b, err := loadApp(root)
	check(t, err)
	b.syncRemote = a.syncRemote
	check(t, b.Sync("user/saves", "", true))
	if calls != 2 {
		t.Fatal("expected two calls")
	}
	check(t, b.Disconnect())
	if b.Sync("user/saves", "", false) == nil {
		t.Fatal("secret retained after disconnect")
	}
}
