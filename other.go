//go:build !windows

package main

import "errors"

func seal(string) ([]byte, error)   { return nil, errors.New("需要 Windows 数据保护 API") }
func unseal([]byte) (string, error) { return "", errors.New("需要 Windows 数据保护 API") }
