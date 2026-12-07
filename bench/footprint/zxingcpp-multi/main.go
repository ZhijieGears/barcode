//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zxingcpp"
	"github.com/ZhijieGears/barcode/bench/footprint/measure/cheap"
)

func main() { cheap.RunC("一图多码", zxingcpp.Prepare, zxingcpp.Run) }
