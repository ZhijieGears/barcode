//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/zxingcpp"
)

func main() {
	measure.RunRead(func(gray []byte, width, height int) { zxingcpp.Read(gray, width, height) })
}
