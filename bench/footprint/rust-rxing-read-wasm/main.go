//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

func main() {
	w, err := rustcall.NewWasm(1 << 16)
	if err != nil {
		panic(err)
	}
	measure.RunRead(func(gray []byte, width, height int) { w.Read(gray, width, height) })
}
