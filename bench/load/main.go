package main

import (
	"fmt"
	"os"
	"path/filepath"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/devkit/go/bench"

	"github.com/ZhijieGears/barcode"
)

func main() {
	dir := filepath.Join(os.TempDir(), "barcode-load")
	err := os.MkdirAll(dir, 0o755)
	if err == nil {
		err = datapack.Install(dir, barcode.Manifest)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	bench.Load(func(lazy bool) (bench.Units, error) {
		c := gearkit.LoadModes()["eager"]
		if lazy {
			c = gearkit.LoadModes()["lazy"]
		}
		_, u, err := barcode.Load(c, dir)
		return u, err
	})
}
