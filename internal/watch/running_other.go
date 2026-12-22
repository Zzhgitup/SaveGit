//go:build !windows

package watch

import "errors"

func Running(paths []string) (map[string]bool, error) {
	for _, path := range paths {
		if path != "" {
			return nil, errors.New("游戏进程检测仅支持 Windows")
		}
	}
	return make(map[string]bool), nil
}
