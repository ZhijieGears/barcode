//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

func main() {
	measure.RunReadC(func(gray []byte, width, height int) { rustcall.ReadCgo(gray, width, height) })
}
