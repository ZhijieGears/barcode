//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zxingcpp"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.RunC("模糊", zxingcpp.Prepare, zxingcpp.Run) }
