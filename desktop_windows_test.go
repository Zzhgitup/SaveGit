//go:build smoke && production

package main

import (
	"context"
	"encoding/json"
	"fmt"
	"golang.org/x/sys/windows"
	"os"
	"path/filepath"
	"runtime"
	"syscall"
	"testing"
	"time"

	wr "github.com/wailsapp/wails/v2/pkg/runtime"
)

// Exercise real Wails bindings and a temporary library. The production executable
// doesn't include this test, require a debugging port or accept browser flags.
func TestDesktop(t *testing.T) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	// Wails initializes COM on the main thread. Go runs each test on a
	// different goroutine, so initialize its locked thread independently.
	if err := windows.CoInitializeEx(0, windows.COINIT_APARTMENTTHREADED); err != nil && err != syscall.Errno(1) {
		t.Fatal(err)
	}
	defer windows.CoUninitialize()
	root, err := os.MkdirTemp("", "SaveGit-WebView2-*")
	check(t, err)
	defer func() {
		// Edge can hold its profile briefly after the last window closes.
		for range 50 {
			if os.RemoveAll(root) == nil {
				return
			}
			time.Sleep(100 * time.Millisecond)
		}
		t.Log("WebView2 profile still open during test teardown")
	}()
	t.Setenv("LOCALAPPDATA", root)
	dir := t.TempDir()
	save := filepath.Join(dir, "slot.sav")
	check(t, os.WriteFile(save, []byte("first"), 0600))
	args, err := json.Marshal([]string{filepath.Join(root, "SaveGit", "Library"), dir})
	check(t, err)
	result := make(chan string, 1)
	err = run(func(ctx context.Context) {
		wr.EventsOnce(ctx, "smoke-result", func(data ...any) {
			result <- fmt.Sprint(data...)
			wr.Quit(ctx)
		})
		wr.WindowExecJS(ctx, `(async ([expected,folder])=>{
   try{
    if(document.querySelector('h1')?.textContent.trim()!=='游戏库') throw Error('Vue did not mount')
    const api=window.go.main.App
    if((await api.State()).Root!==expected)throw Error('Wrong library root')
    const id=await api.SaveGame({Name:'测试游戏',Dir:folder,Cover:0})
    await api.Backup(id,'original')
    const s=(await api.State()).History[0]
    if((await api.Files(s.ID))[0].path!=='slot.sav') throw Error('File missing')
    await api.Verify(s.ID)
    await api.Restore(s.ID,folder)
    if((await api.State()).History.length!==2) throw Error('No safety snapshot')
    window.runtime.EventsEmit('smoke-result','ok')
   }catch(e){window.runtime.EventsEmit('smoke-result','failed: '+String(e))}
  })(`+string(args)+`)`)
	})
	check(t, err)
	select {
	case outcome := <-result:
		if outcome != "ok" {
			t.Fatal(outcome)
		}
	default:
		t.Fatal("WebView2 closed before test completed")
	}
	body, err := os.ReadFile(save)
	check(t, err)
	if string(body) != "first" {
		t.Fatal("restore mismatch")
	}
}
