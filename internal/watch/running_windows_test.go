package watch

import (
	"os"
	"testing"
)

func TestDetectSelf(t *testing.T) {
	exe, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	status, err := Running([]string{exe})
	if err != nil || !status[exe] {
		t.Fatalf("did not find test executable: %v, %v", status, err)
	}
}
