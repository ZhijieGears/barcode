package zxingwasm

import (
	"context"
	"errors"
	"os"
	"sync"

	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/barcode"
	"github.com/ZhijieGears/barcode/zxing"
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
