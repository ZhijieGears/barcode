package measure

import (
	"image"
	"image/draw"
	_ "image/png"
	"os"
	"path/filepath"
	"runtime"

	"github.com/ZhijieGears/devkit/go/bench"
)

func photos() []*image.Gray {
	files, err := filepath.Glob(filepath.Join("images", "zxing", "*", "*.png"))
	if err != nil || len(files) == 0 {
		panic("no images in images/zxing")
	}
	out := make([]*image.Gray, len(files))
	for i, f := range files {
		r, err := os.Open(f)
		if err != nil {
			panic(err)
		}
		img, _, err := image.Decode(r)
		_ = r.Close()
		if err != nil {
			panic(err)
		}
		g := image.NewGray(img.Bounds())
		draw.Draw(g, g.Rect, img, img.Bounds().Min, draw.Src)
		out[i] = g
	}
	return out
}

func RunRead(read func(gray []byte, width, height int)) {
	bench.Footprint(photos, func(g *image.Gray) { read(g.Pix, g.Rect.Dx(), g.Rect.Dy()) })
}

func RunReadC(read func(gray []byte, width, height int)) {
	gs := photos()
	for range 100 {
		for _, g := range gs {
			read(g.Pix, g.Rect.Dx(), g.Rect.Dy())
		}
	}
	gs = nil
	report()
	runtime.KeepAlive(read)
}
