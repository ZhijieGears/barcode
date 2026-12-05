//go:build native

package compare

import (
	"strconv"
	"strings"
	"sync"

	"github.com/ZhijieGears/barcode/bench/rustcall"
)

var rustWasm = sync.OnceValue(func() *rustcall.Wasm {
	w, err := rustcall.NewWasm(1 << 16)
	if err != nil {
		panic(err)
	}
	return w
})

func rustRequest(lib uint32, in Input) (rustcall.Request, bool) {
	r := rustcall.Request{Lib: lib, Data: []byte(in.Value)}
	base, gs1 := strings.CutPrefix(in.Symbology, "gs1-")
	switch base {
	case "qr":
		r.Sym, r.ECC = rustcall.SymQR, int32(strings.Index("LMQH", in.ECC))
	case "datamatrix":
		r.Sym = rustcall.SymDataMatrix
	case "pdf417":
		level, _ := strconv.Atoi(in.ECC)
		r.Sym, r.ECC = rustcall.SymPDF417, int32(level)
	case "aztec":
		percent, _ := strconv.Atoi(in.ECC)
		r.Sym, r.ECC = rustcall.SymAztec, int32(percent)
	default:
		return r, false
	}
	if gs1 {
		r.Flags |= rustcall.FlagGS1
		r.Data = []byte(gs1ElementString(in.Value))
	} else if !latin1(in.Value) {
		r.Flags |= rustcall.FlagUTF8
	}
	return r, true
}

func rustCandidate(lib uint32, wasm bool) func(in Input) func() any {
	return func(in Input) func() any {
		r, ok := rustRequest(lib, in)
		if !ok {
			return func() any { return nil }
		}
		if wasm {
			w := rustWasm()
			return func() any { return rustcall.Rows(w.Encode(r)) }
		}
		return func() any { return rustcall.Rows(rustcall.Cgo(r)) }
	}
}

func rxingRead(wasm bool) func(in Input) func() any {
	return func(in Input) func() any {
		read := rustcall.ReadCgo
		if wasm {
			read = rustWasm().Read
		}
		return func() any {
			rs := read(in.Image.Pix, in.Image.Rect.Dx(), in.Image.Rect.Dy())
			found := make([]readText, len(rs))
			for i, r := range rs {
				found[i] = readText{r.Format, r.Text}
			}
			return found
		}
	}
}

var readCandidatesWithRust = append(readCandidates, []Candidate{
	{"rxing (Rust, cgo)", rxingRead(false), readModules, "rust-rxing-read-cgo"},
	{"rxing (Rust, WASM)", rxingRead(true), readModules, "rust-rxing-read-wasm"},
}...)

func rustCandidates(name string, lib uint32) []Candidate {
	foot := "rust-" + strings.ToLower(strings.NewReplacer("_", "", "-", "").Replace(name))
	return []Candidate{
		{name + " (Rust, cgo)", rustCandidate(lib, false), rowsModules, foot + "-cgo"},
		{name + " (Rust, WASM)", rustCandidate(lib, true), rowsModules, foot + "-wasm"},
	}
}
