//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/rustfoot"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

func main() { rustfoot.Run(rustcall.LibDataMatrix, []uint32{rustcall.SymDataMatrix}, false) }
