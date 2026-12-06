// Package zxingwasm reads the read cases with the Gear's reader: zxing-cpp 3.2.1 built for WebAssembly, the zxing.wasm
// that gear.yaml lists, run by wazero.
package zxingwasm

import (
	"context"
	"errors"
	"image"
	"os"
	"sync"

	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/barcode"
	"github.com/ZhijieGears/barcode/zxing"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

func Wasm() ([]byte, error) {
	m, err := datapack.ParseManifest(barcode.Manifest)
	if err != nil {
		return nil, err
	}
	for _, d := range m.Data {
		if d.Name == "zxing" {
			path, err := datapack.Fetch(d.Release, d.SHA256)
			if err != nil {
				return nil, err
			}
			return os.ReadFile(path)
		}
	}
	return nil, errors.New("gear.yaml lists no zxing")
}

var reader = sync.OnceValues(func() (*zxing.Reader, error) {
	b, err := Wasm()
	if err != nil {
		return nil, err
	}
	return zxing.New(b, 1)
})

func Load() error {
	_, err := reader()
	return err
}

func Read(gray []byte, width, height int) ([]zxing.Symbol, error) {
	r, err := reader()
	if err != nil {
		return nil, err
	}
	return r.Read(context.Background(), gray, width, height, "")
}

func Prepare(c map[string]any) any {
	if err := Load(); err != nil {
		panic(err)
	}
	return value.Image(c)
}

func Run(in any) any {
	img, _ := in.(*image.Gray)
	rs, err := Read(img.Pix, img.Rect.Dx(), img.Rect.Dy())
	if err != nil {
		return nil
	}
	found := make([]value.Found, len(rs))
	for i, r := range rs {
		found[i] = value.Found{Format: r.Format, Text: r.Text}
	}
	return found
}
