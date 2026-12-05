package main

import (
	"image"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/gozxingread"
)

func main() {
	measure.RunRead(func(gray []byte, width, height int) {
		gozxingread.Read(&image.Gray{Pix: gray, Stride: width, Rect: image.Rect(0, 0, width, height)})
	})
}
