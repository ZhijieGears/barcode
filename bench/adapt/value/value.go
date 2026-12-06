package value

import (
	"image"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"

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

// Mod10 is the GS1 check digit of digits (GS1 General Specifications 24.0 section 7.9.1): weights 3 and 1 from the
// right; ITF and ITF-14 use it.
func Mod10(digits string) string {
	sum := 0
	for i := range len(digits) {
		d := int(digits[len(digits)-1-i] - '0')
		if i%2 == 0 {
			d *= 3
		}
		sum += d
	}
	return string(rune('0' + (10-sum%10)%10))
}

// Mod43 is the Code 39 check character of v (ISO/IEC 16388 annex A): the sum of the character values modulo 43.
func Mod43(v string) string {
	const chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%"
	sum := 0
	for _, r := range v {
		sum += strings.IndexRune(chars, r)
	}
	return string(chars[sum%43])
}
