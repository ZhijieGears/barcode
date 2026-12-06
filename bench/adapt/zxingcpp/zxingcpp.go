//go:build native

// Package zxingcpp reads the read cases with zxing-cpp 3.2.1 through cgo (bench/zxingcpp).
package zxingcpp

import (
	"image"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
	"github.com/ZhijieGears/barcode/bench/zxingcpp"
)

func Prepare(c map[string]any) any { return value.Image(c) }

func Run(in any) any {
	img, _ := in.(*image.Gray)
	rs := zxingcpp.Read(img.Pix, img.Rect.Dx(), img.Rect.Dy())
	found := make([]value.Found, len(rs))
	for i, r := range rs {
		found[i] = value.Found{Format: r.Format, Text: r.Text}
	}
	return found
}
