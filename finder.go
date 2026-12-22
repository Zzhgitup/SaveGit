package main

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"unicode"
)

// Candidates only reads folder names immediately under common save locations.
// A name match never enrolls a folder for backup automatically.
func (a *App) Candidates(name string) []string {
	home, _ := os.UserHomeDir()
	roots := []string{os.Getenv("APPDATA"), os.Getenv("LOCALAPPDATA")}
	if home != "" {
		for _, sub := range []string{"Saved Games", "Documents/My Games", "Documents", "AppData/LocalLow"} {
			roots = append(roots, filepath.Join(home, sub))
		}
	}
	if shared := os.Getenv("PUBLIC"); shared != "" {
		roots = append(roots, filepath.Join(shared, "Documents"))
	}
	return candidates(name, roots)
}

func key(s string) string {
	return strings.Map(func(c rune) rune {
		if !unicode.IsLetter(c) && !unicode.IsNumber(c) {
			return -1
		}
		return unicode.ToLower(c)
	}, s)
}
func candidates(name string, roots []string) []string {
	query := key(name)
	var result []string
	if len([]rune(query)) < 2 {
		return result
	}
	for _, dir := range roots {
		if !filepath.IsAbs(dir) {
			continue
		}
		children, err := os.ReadDir(dir)
		if err != nil {
			continue
		}
		for _, child := range children {
			if !child.IsDir() || !strings.Contains(key(child.Name()), query) {
				continue
			}
			candidate := filepath.Join(dir, child.Name())
			for _, sub := range []string{"Saved/SaveGames", "SaveGames", "Saves", "Save"} {
				path := filepath.Join(candidate, sub)
				if info, err := os.Lstat(path); err == nil && info.IsDir() {
					candidate = path
					break
				}
			}
			if !slices.Contains(result, candidate) {
				result = append(result, candidate)
			}
			if len(result) == 15 {
				return result
			}
		}
	}
	return result
}
