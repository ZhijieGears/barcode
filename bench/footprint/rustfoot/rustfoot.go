//go:build native

package rustfoot

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

var syms = map[string]uint32{
	"qr": rustcall.SymQR, "datamatrix": rustcall.SymDataMatrix, "pdf417": rustcall.SymPDF417, "aztec": rustcall.SymAztec,
}

var defaultECC = map[uint32]int32{rustcall.SymQR: 1, rustcall.SymPDF417: 2, rustcall.SymAztec: 23}

func Run(lib uint32, symbologies []uint32, wasm bool) {
	encode, run := rustcall.Cgo, measure.RunC
	if wasm {
		w, err := rustcall.NewWasm(1 << 16)
		if err != nil {
			panic(err)
		}
		encode, run = w.Encode, measure.Run
	}
	run("encode-matrix.json", func(v measure.Value) {
		sym, ok := syms[v.Symbology]
		if !ok {
			return
		}
		for _, s := range symbologies {
			if s == sym {
				encode(rustcall.Request{Lib: lib, Sym: sym, ECC: defaultECC[sym], Flags: rustcall.FlagUTF8, Data: []byte(v.Value)})
			}
		}
	})
}
