package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zxingwasm"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("实拍照片", zxingwasm.Prepare, zxingwasm.Run) }
