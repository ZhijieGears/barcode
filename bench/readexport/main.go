package main

import (
	"encoding/hex"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"github.com/ZhijieGears/barcode/bench/compare"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: readexport DIR")
		os.Exit(2)
	}
	if err := export(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func export(dir string) error {
	if err := os.MkdirAll(dir, 0o750); err != nil {
		return err
	}
	var manifest strings.Builder
	for pi, part := range compare.ReadParts {
		inputs, err := compare.ReadInputs(part)
		if err != nil {
			return err
		}
		for i, in := range inputs {
			name := fmt.Sprintf("%d-%03d.gray", pi, i)
			if err := os.WriteFile(filepath.Join(dir, name), in.Pix, 0o600); err != nil {
				return err
			}
			partial := 0
			if in.Partial {
				partial = 1
			}
			fmt.Fprintf(&manifest, "%s\t%s\t%d\t%d\t%d\t%s\n", part, name, in.Width, in.Height, partial, hex.EncodeToString([]byte(in.Want)))
		}
	}
	return os.WriteFile(filepath.Join(dir, "manifest.tsv"), []byte(manifest.String()), 0o600)
}
