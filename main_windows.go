package main

import (
	"context"
	"embed"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"unsafe"

	"github.com/wailsapp/wails/v2"
	"github.com/wailsapp/wails/v2/pkg/options"
	"github.com/wailsapp/wails/v2/pkg/options/assetserver"
	"github.com/wailsapp/wails/v2/pkg/options/windows"
	wr "github.com/wailsapp/wails/v2/pkg/runtime"
	win "golang.org/x/sys/windows"
)

//go:embed all:ui/dist
var web embed.FS

func main() {
	if err := run(nil); err != nil {
		msg, _ := win.UTF16PtrFromString(fmt.Sprintf("无法启动 SaveGit：%v", err))
		title, _ := win.UTF16PtrFromString("SaveGit")
		win.MessageBox(0, msg, title, win.MB_ICONERROR)
	}
}
func run(ready func(context.Context)) error {
	base := os.Getenv("LOCALAPPDATA")
	if !filepath.IsAbs(base) {
		return fmt.Errorf("未找到本地应用数据目录")
	}
	app, err := loadApp(filepath.Join(base, "SaveGit", "Library"))
	if err != nil {
		return err
	}
	var init, start sync.Once
	setup := func(c context.Context) { init.Do(func() { app.ctx = c }) }
	monitorCtx, cancel := context.WithCancel(context.Background())
	defer cancel()
	return wails.Run(&options.App{
		Title: "SaveGit", Width: 1180, Height: 790, MinWidth: 900, MinHeight: 610,
		BackgroundColour:   options.NewRGB(249, 250, 253),
		AssetServer:        &assetserver.Options{Assets: web},
		Windows:            &windows.Options{Theme: windows.Light, DisablePinchZoom: true, WebviewUserDataPath: filepath.Join(base, "SaveGit", "WebView")},
		SingleInstanceLock: &options.SingleInstanceLock{UniqueId: "daa74455-17e2-47b9-adab-a5cc41ba057a"},
		OnStartup:          setup,
		OnDomReady: func(c context.Context) {
			setup(c)
			if ready != nil {
				ready(c)
			}
			start.Do(func() { go app.monitor(monitorCtx, func(event string) { wr.EventsEmit(c, event) }) })
		},
		OnBeforeClose: func(c context.Context) bool {
			if app.mu.TryLock() {
				app.mu.Unlock()
				cancel()
				return false
			}
			wr.EventsEmit(c, "working")
			return true
		},
		OnShutdown: func(c context.Context) { cancel() },
		Bind:       []interface{}{app},
	})
}

func (a *App) PickFolder() (string, error) {
	return wr.OpenDirectoryDialog(a.ctx, wr.OpenDialogOptions{Title: "选择游戏的存档文件夹", CanCreateDirectories: true})
}
func (a *App) PickExe() (string, error) {
	return wr.OpenFileDialog(a.ctx, wr.OpenDialogOptions{Title: "选择游戏实际运行的 EXE", Filters: []wr.FileFilter{{DisplayName: "游戏程序 (*.exe)", Pattern: "*.exe"}}})
}
func (a *App) Help(kind string) {
	url := map[string]string{"repo": "https://github.com/new?visibility=private", "token": "https://github.com/settings/personal-access-tokens/new", "source": "https://github.com/Zzhgitup/SaveGit"}[kind]
	if url != "" {
		wr.BrowserOpenURL(a.ctx, url)
	}
}

func seal(token string) ([]byte, error)  { return protect([]byte(token), false) }
func unseal(data []byte) (string, error) { v, err := protect(data, true); return string(v), err }
func protect(b []byte, decrypt bool) ([]byte, error) {
	if len(b) == 0 || len(b) > 64*1024 {
		return nil, fmt.Errorf("无效令牌")
	}
	in := win.DataBlob{Size: uint32(len(b)), Data: &b[0]}
	var out win.DataBlob
	var err error
	if decrypt {
		err = win.CryptUnprotectData(&in, nil, nil, 0, nil, win.CRYPTPROTECT_UI_FORBIDDEN, &out)
	} else {
		err = win.CryptProtectData(&in, nil, nil, 0, nil, win.CRYPTPROTECT_UI_FORBIDDEN, &out)
	}
	if err != nil {
		return nil, err
	}
	defer win.LocalFree(win.Handle(unsafe.Pointer(out.Data)))
	return slices.Clone(unsafe.Slice(out.Data, int(out.Size))), nil
}
