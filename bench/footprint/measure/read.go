package measure

import (
	"image"
	"image/draw"
	_ "image/png"
	"os"
	"path/filepath"
	"runtime"
)

func RunRead(read func(gray []byte, width, height int)) {
	files, err := filepath.Glob(filepath.Join("images", "zxing", "*", "*.png"))
	if err != nil || len(files) == 0 {
		panic("no images in images/zxing")
	}
	for _, f := range files {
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
		read(g.Pix, g.Rect.Dx(), g.Rect.Dy())
	}
	report()
	runtime.KeepAlive(read)
}
