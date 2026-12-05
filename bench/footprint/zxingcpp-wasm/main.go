package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/zxingwasm"
)

func main() {
	measure.RunRead(func(gray []byte, width, height int) { _, _ = zxingwasm.Read(gray, width, height) })
}
