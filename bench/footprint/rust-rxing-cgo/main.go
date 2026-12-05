//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/rustfoot"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

func main() {
	rustfoot.Run(rustcall.LibRxing, []uint32{rustcall.SymQR, rustcall.SymDataMatrix, rustcall.SymPDF417, rustcall.SymAztec}, false)
}
