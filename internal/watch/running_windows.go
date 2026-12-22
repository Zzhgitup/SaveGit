package watch

import (
	"fmt"
	"unsafe"

	"golang.org/x/sys/windows"
)

// Running reports the state of each non-empty executable path, retaining
// the caller's original key. Unreadable matching processes count as running.
func Running(paths []string) (map[string]bool, error) {
	m := newMatcher(paths)
	if len(m.status) == 0 {
		return m.status, nil
	}
	snapshot, err := windows.CreateToolhelp32Snapshot(windows.TH32CS_SNAPPROCESS, 0)
	if err != nil {
		return nil, fmt.Errorf("无法读取进程列表：%w", err)
	}
	defer windows.CloseHandle(snapshot)

	var entry windows.ProcessEntry32
	entry.Size = uint32(unsafe.Sizeof(entry))
	err = windows.Process32First(snapshot, &entry)
	for err == nil {
		m.observe(windows.UTF16ToString(entry.ExeFile[:]), entry.ProcessID, processImage)
		err = windows.Process32Next(snapshot, &entry)
	}
	if err != windows.ERROR_NO_MORE_FILES {
		return nil, fmt.Errorf("进程列表读取不完整：%w", err)
	}
	return m.status, nil
}

func processImage(pid uint32) (string, error) {
	process, err := windows.OpenProcess(windows.PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
	if err != nil {
		return "", err
	}
	defer windows.CloseHandle(process)
	var buffer [32768]uint16
	n := uint32(len(buffer))
	if err := windows.QueryFullProcessImageName(process, 0, &buffer[0], &n); err != nil {
		return "", err
	}
	return windows.UTF16ToString(buffer[:n]), nil
}
