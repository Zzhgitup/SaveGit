package main

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"time"

	"github.com/Zzhgitup/SaveGit/internal/cloud"
	"github.com/Zzhgitup/SaveGit/internal/vault"
	"github.com/Zzhgitup/SaveGit/internal/watch"
)

type Game struct {
	ID    string
	Name  string
	Dir   string
	Exe   string
	Cover int
	Star  bool
	Auto  bool
}

type Settings struct {
	Games    []Game
	Repo     string
	AutoSync bool
	LastSync string
	Uploaded []string
}

type config struct {
	Settings
	Protected []byte
}

type Entry struct {
	ID, GameID, Name, CreatedAt, Note string
	Size                              int64
	Count                             int
}

type State struct {
	Settings
	Root    string
	History []Entry
	Running map[string]bool
	Warning string
	Used    int64
}
type Summary struct {
	Count int
	Size  int64
}

type App struct {
	mu         sync.Mutex
	root       string
	cfg        config
	ctx        context.Context
	warning    string
	syncRemote func(context.Context, string, string, string) ([]string, error)
}

func loadApp(root string) (*App, error) {
	if err := os.MkdirAll(root, 0700); err != nil {
		return nil, err
	}
	a := &App{root: root, ctx: context.Background(), syncRemote: cloud.Sync}
	data, err := os.ReadFile(filepath.Join(root, "library.json"))
	if errors.Is(err, os.ErrNotExist) {
		return a, nil
	}
	if err != nil {
		return nil, err
	}
	if err = json.Unmarshal(data, &a.cfg); err != nil {
		return nil, fmt.Errorf("游戏库配置读取失败，原文件已保留：%w", err)
	}
	return a, nil
}

func (a *App) persist(next config) error {
	data, err := json.MarshalIndent(next, "", "  ")
	if err != nil {
		return err
	}
	f, err := os.CreateTemp(a.root, ".library-*")
	if err != nil {
		return err
	}
	defer os.Remove(f.Name())
	_, err = f.Write(data)
	if err == nil {
		err = f.Sync()
	}
	closeErr := f.Close()
	if err != nil {
		return err
	}
	if closeErr != nil {
		return closeErr
	}
	if err = os.Rename(f.Name(), filepath.Join(a.root, "library.json")); err != nil {
		return err
	}
	a.cfg = next
	return nil
}

func (a *App) paths() []string {
	var p []string
	for _, g := range a.cfg.Games {
		if g.Exe != "" {
			p = append(p, g.Exe)
		}
	}
	return p
}

func (a *App) State() (State, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	list, err := vault.List(a.root)
	if err != nil {
		return State{}, err
	}
	state := State{Settings: a.cfg.Settings, Root: a.root, Warning: a.warning}
	state.Games = slices.Clone(state.Games)
	state.Running, err = watch.Running(a.paths())
	if err != nil {
		state.Warning = err.Error()
	}
	seen := map[string]bool{}
	for _, s := range list {
		state.History = append(state.History, Entry{s.ID, s.GameID, s.Name, s.CreatedAt, s.Note, s.Size, len(s.Files)})
		if findGame(state.Games, s.GameID) < 0 {
			state.Games = append(state.Games, Game{ID: s.GameID, Name: s.Name, Cover: len(state.Games) % 6})
		}
		for _, f := range s.Files {
			if !seen[f.Hash] {
				seen[f.Hash] = true
				state.Used += f.Size
			}
		}
	}
	return state, nil
}
func findGame(games []Game, id string) int {
	return slices.IndexFunc(games, func(g Game) bool { return g.ID == id })
}
func (a *App) getGame(id string) (Game, error) {
	i := findGame(a.cfg.Games, id)
	if i < 0 {
		return Game{}, errors.New("请先关联本机的存档文件夹")
	}
	return a.cfg.Games[i], nil
}

// Disallow selecting a whole profile or common parent folder as a save.
func (a *App) checkDir(dir string) error {
	if !filepath.IsAbs(dir) || filepath.Dir(dir) == dir || strings.HasPrefix(dir, `\\`) {
		return errors.New("请选择本地的具体存档子目录")
	}
	home, _ := os.UserHomeDir()
	protected := []string{home, os.Getenv("PUBLIC"), os.Getenv("APPDATA"), os.Getenv("LOCALAPPDATA"), os.Getenv("SystemRoot"), os.Getenv("ProgramFiles"), os.Getenv("ProgramData")}
	for _, p := range []string{"Documents", "Desktop", "Downloads", "AppData", "AppData/LocalLow", "Saved Games"} {
		protected = append(protected, filepath.Join(home, p))
	}
	for _, d := range protected {
		if d != "" && strings.EqualFold(dir, filepath.Clean(d)) {
			return errors.New("目录范围过大，请只选择单个游戏的存档文件夹")
		}
	}
	return nil
}

func (a *App) Inspect(dir string) (Summary, error) {
	dir = filepath.Clean(dir)
	if err := a.checkDir(dir); err != nil {
		return Summary{}, err
	}
	n, size, err := vault.Inspect(a.root, dir)
	return Summary{n, size}, err
}
func (a *App) SaveGame(g Game) (string, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	g.Name = strings.TrimSpace(g.Name)
	g.Dir = filepath.Clean(g.Dir)
	if g.Name == "" || len(g.Name) > 512 || g.Cover < 0 || g.Cover >= 6 {
		return "", errors.New("请检查游戏名称和封面")
	}
	if g.Exe != "" {
		f, err := os.Stat(g.Exe)
		if !filepath.IsAbs(g.Exe) || !strings.EqualFold(filepath.Ext(g.Exe), ".exe") || err != nil || !f.Mode().IsRegular() {
			return "", errors.New("请选择有效的游戏 EXE 文件")
		}
	} else {
		g.Auto = false
	}
	if _, err := a.Inspect(g.Dir); err != nil {
		return "", err
	}
	for _, other := range a.cfg.Games {
		if other.ID == g.ID {
			continue
		}
		p, q := strings.ToLower(g.Dir)+string(os.PathSeparator), strings.ToLower(other.Dir)+string(os.PathSeparator)
		if strings.HasPrefix(p, q) || strings.HasPrefix(q, p) {
			return "", fmt.Errorf("该目录与「%s」的存档重叠", other.Name)
		}
	}
	next := a.cfg
	next.Games = slices.Clone(next.Games)
	if i := findGame(next.Games, g.ID); i >= 0 {
		next.Games[i] = g
	} else {
		if g.ID == "" {
			var id [16]byte
			rand.Read(id[:])
			g.ID = hex.EncodeToString(id[:])
		} else {
			history, err := vault.List(a.root)
			if err != nil {
				return "", err
			}
			if !slices.ContainsFunc(history, func(s vault.Snapshot) bool { return s.GameID == g.ID }) {
				return "", errors.New("没有找到游戏的历史记录")
			}
		}
		next.Games = append(next.Games, g)
	}
	return g.ID, a.persist(next)
}

// Detach stops monitoring without deleting saves or history.
func (a *App) Detach(id string) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	next := a.cfg
	next.Games = slices.DeleteFunc(slices.Clone(next.Games), func(g Game) bool { return g.ID == id })
	return a.persist(next)
}
func (a *App) available(g Game) error {
	if err := a.checkDir(g.Dir); err != nil {
		return err
	}
	if g.Exe != "" {
		status, err := watch.Running([]string{g.Exe})
		if err != nil {
			return err
		}
		if status[g.Exe] {
			return errors.New("游戏仍在运行或进程状态不明，请退出后再试")
		}
	}
	return nil
}
func (a *App) Backup(id, note string) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	g, err := a.getGame(id)
	if err != nil {
		return err
	}
	if err = a.available(g); err != nil {
		return err
	}
	if _, err = vault.Backup(a.root, g.ID, g.Name, g.Dir, strings.TrimSpace(note)); err != nil {
		return err
	}
	a.afterBackup()
	return nil
}
func (a *App) afterBackup() {
	a.warning = ""
	if a.cfg.AutoSync {
		if err := a.sync(a.cfg, ""); err != nil {
			a.warning = "本地快照已保存，云同步失败：" + err.Error()
		}
	}
}
func (a *App) snapshot(id string) (vault.Snapshot, error) {
	list, err := vault.List(a.root)
	if err != nil {
		return vault.Snapshot{}, err
	}
	for _, s := range list {
		if s.ID == id {
			return s, nil
		}
	}
	return vault.Snapshot{}, errors.New("未找到快照")
}
func (a *App) Files(id string) ([]vault.File, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	s, err := a.snapshot(id)
	return s.Files, err
}
func (a *App) Verify(id string) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	s, err := a.snapshot(id)
	if err != nil {
		return err
	}
	return vault.Verify(a.root, s)
}
func (a *App) Restore(id, expectedDir string) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	s, err := a.snapshot(id)
	if err != nil {
		return err
	}
	g, err := a.getGame(s.GameID)
	if err != nil {
		return err
	}
	if expectedDir != g.Dir {
		return errors.New("恢复目录已变更，请重新确认")
	}
	if err = a.available(g); err != nil {
		return err
	}
	return vault.Restore(a.root, s, g.Dir)
}

// A token never crosses the binding back into the webview. Changing repositories
// always requires a new explicit credential.
func (a *App) sync(next config, token string) error {
	if token == "" {
		if next.Repo == "" || next.Repo != a.cfg.Repo || len(next.Protected) == 0 {
			return errors.New("请为该仓库填写访问令牌")
		}
		var err error
		token, err = unseal(next.Protected)
		if err != nil {
			return errors.New("当前 Windows 用户无法解密令牌，请重新输入")
		}
	} else {
		enc, err := seal(token)
		if err != nil {
			return err
		}
		next.Protected = enc
	}
	ctx, cancel := context.WithTimeout(a.ctx, 15*time.Minute)
	defer cancel()
	uploaded, err := a.syncRemote(ctx, a.root, next.Repo, token)
	if err != nil {
		return err
	}
	next.Uploaded = uploaded
	next.LastSync = time.Now().UTC().Format(time.RFC3339Nano)
	return a.persist(next)
}
func (a *App) Sync(repo, token string, auto bool) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	next := a.cfg
	next.Repo = strings.TrimSpace(repo)
	next.AutoSync = auto
	if err := a.sync(next, strings.TrimSpace(token)); err != nil {
		return err
	}
	a.warning = ""
	return nil
}
func (a *App) Disconnect() error {
	a.mu.Lock()
	defer a.mu.Unlock()
	next := config{Settings: Settings{Games: a.cfg.Games}}
	a.warning = ""
	return a.persist(next)
}

func (a *App) monitor(ctx context.Context, changed func(string)) {
	var previous map[string]bool
	tick := time.NewTicker(2 * time.Second)
	defer tick.Stop()
	t := watch.Tracker{}
	for {
		select {
		case <-ctx.Done():
			return
		case now := <-tick.C:
			if !a.mu.TryLock() {
				continue
			}
			running, err := watch.Running(a.paths())
			if err != nil {
				a.mu.Unlock()
				continue
			}
			exited := t.Update(now, running)
			dirty := false
			for _, g := range a.cfg.Games {
				if g.Auto && slices.Contains(exited, g.Exe) {
					dirty = true
					err = a.available(g)
					if err == nil {
						_, err = vault.Backup(a.root, g.ID, g.Name, g.Dir, "退出游戏时自动备份")
					}
					if err != nil {
						a.warning = g.Name + " 自动备份失败：" + err.Error()
					} else {
						a.afterBackup()
					}
				}
			}
			a.mu.Unlock()
			if dirty {
				changed("changed")
			} else if !maps.Equal(previous, running) {
				changed("status")
			}
			previous = running
		}
	}
}
