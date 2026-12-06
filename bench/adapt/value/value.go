// Package value takes what the adapters of bench/adapt need from a case of tests/cases: the encode cases that every
// candidate can write alike (no option but the error correction level) and, for the read parts, the image.
package value

import (
	"image"
	"os"
	"path/filepath"
	"runtime"
	"slices"

	"github.com/ZhijieGears/barcode/internal/casejson"
)

type Linear struct {
	Symbology, Value, Data string
	AddCheck               bool
}

type Matrix struct {
	Symbology, Value, ECC string
}

func params(c map[string]any) map[string]any {
	p, _ := c["params"].(map[string]any)
	return p
}

func plain(c map[string]any, allowed ...string) bool {
	if c["valid"] != true {
		return false
	}
	for k := range params(c) {
		if !slices.Contains(allowed, k) {
			return false
		}
	}
	return true
}

func Of(c map[string]any) string {
	s, _ := params(c)["symbology"].(string)
	return s
}

func PlainLinear(c map[string]any) bool { return plain(c, "symbology", "add_check") }

func PlainMatrix(c map[string]any) bool { return plain(c, "symbology", "ecc") }

func LinearOf(c map[string]any) Linear {
	v, _ := c["value"].(string)
	d, _ := c["data"].(string)
	check, _ := params(c)["add_check"].(bool)
	return Linear{Of(c), v, d, check}
}

// MatrixOf takes the level the case asks for, else the Gear's default (README): QR M, Han Xin L2, Aztec 23%, PDF417
// the level the case chose by its size.
func MatrixOf(c map[string]any) Matrix {
	v, _ := c["value"].(string)
	ecc, _ := params(c)["ecc"].(string)
	sym := Of(c)
	if ecc == "" {
		chosen, _ := c["ecc"].(string)
		ecc = map[string]string{"qr": "M", "gs1-qr": "M", "hanxin": "L2", "aztec": "23", "gs1-aztec": "23", "pdf417": chosen}[sym]
	}
	return Matrix{sym, v, ecc}
}

func Image(c map[string]any) *image.Gray {
	g, _ := c["image"].(*image.Gray)
	return g
}

// Root is the Gear's root directory, found from this file's path so that bench/compare and the footprint programs,
// which run in different directories, read the same files.
func Root() string {
	_, file, _, _ := runtime.Caller(0)
	return filepath.Join(filepath.Dir(file), "..", "..", "..")
}

func Cases(file string) []map[string]any {
	b, err := os.ReadFile(filepath.Join(Root(), "tests", "cases", file))
	if err != nil {
		panic(err)
	}
	var f struct{ Cases []map[string]any }
	if err := casejson.Decode(b, &f); err != nil {
		panic(err)
	}
	return f.Cases
}

type Found struct{ Format, Text string }
