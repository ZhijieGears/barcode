package ops

import (
	"strings"

	"github.com/ZhijieGears/barcode/gen"
)

// Widths of the number set A (L) digits, space first, ISO/IEC 15420; set C (R) has the same widths bar
// first, set B (G) the widths reversed.
var eanL = [10]string{"3211", "2221", "2122", "1411", "1132", "1231", "1114", "1312", "1213", "3112"}

// Number sets of the six left digits by the leading digit of EAN-13, ISO/IEC 15420 ("G" is set B).
var ean13Parity = [10]string{
	"LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL",
}

// Number sets of UPC-E's six digits for number system 0 by the check digit, ISO/IEC 15420 (number system
// 1 swaps them).
var upceParity = [10]string{
	"GGGLLL", "GGLGLL", "GGLLGL", "GGLLLG", "GLGGLL", "GLLGGL", "GLLLGG", "GLGLGL", "GLGLLG", "GLLGLG",
}

// Number sets of the five digit add-on by its check value, ISO/IEC 15420.
var addOn5Parity = [10]string{"GGLLL", "GLGLL", "GLLGL", "GLLLG", "LGGLL", "LLGGL", "LLLGG", "LGLGL", "LGLLG", "LLGLG"}

func reverse(s string) string {
	b := []byte(s)
	for i, j := 0, len(b)-1; i < j; i, j = i+1, j-1 {
		b[i], b[j] = b[j], b[i]
	}
	return string(b)
}

func appendDigit(b []byte, d byte, set byte) []byte {
	w := eanL[d-'0']
	switch set {
	case 'L':
		return appendWidths(b, w, false)
	case 'G':
		return appendWidths(b, reverse(w), false)
	}
	return appendWidths(b, w, true)
}

func upceToUPCA(d string) string {
	ns, x := d[:1], d[1:7]
	switch x[5] {
	case '0', '1', '2':
		return ns + x[0:2] + x[5:6] + "0000" + x[2:5]
	case '3':
		return ns + x[0:3] + "00000" + x[3:5]
	case '4':
		return ns + x[0:4] + "00000" + x[4:5]
	}
	return ns + x[0:5] + "0000" + x[5:6]
}

// withCheck completes digits that lack their GS1 check digit (n digits without it) and checks one given.
func withCheck(d string, n int, payload func(string) string) (string, gen.ValueProblem) {
	switch len(d) {
	case n:
		return d + string(gtinCheck(payload(d))), ""
	case n + 1:
		if gtinCheck(payload(d[:n])) != d[n] {
			return "", ProblemChecksum
		}
		return d, ""
	}
	return "", ProblemLength
}

func same(s string) string { return s }

type eanKind int

const (
	ean13 eanKind = iota
	ean8
	upcA
	upcE
)

func encodeEANUPC(sym eanKind, v string) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	main, add, hasAdd := strings.Cut(v, "+")
	if !allDigits(main) || (hasAdd && !allDigits(add)) {
		if main == "" {
			return nil, ProblemEmpty
		}
		return nil, ProblemCharset
	}
	if hasAdd && len(add) != 2 && len(add) != 5 {
		return nil, ProblemLength
	}
	l := &Linear{DefaultHeight: 69}
	var p gen.ValueProblem
	switch sym {
	case ean13:
		if main, p = withCheck(main, 12, same); p != "" {
			return nil, p
		}
		l.Quiet = [2]int{11, 7}
		l.Bars = ean13Modules(main)
		l.Long = longAt(95, 0, 3, 45, 50, 92, 95)
		l.Digits = append(l.Digits, placed{s: main[:1], x: -5.5})
		l.Digits = append(l.Digits, spread(main[1:7], 3)...)
		l.Digits = append(l.Digits, spread(main[7:], 50)...)
	case upcA:
		if main, p = withCheck(main, 11, same); p != "" {
			return nil, p
		}
		l.Quiet = [2]int{9, 9}
		l.Bars = ean13Modules("0" + main)
		l.Long = longAt(95, 0, 10, 45, 50, 85, 95)
		l.Digits = append(l.Digits, placed{s: main[:1], x: -4.5})
		l.Digits = append(l.Digits, spread(main[1:6], 10)...)
		l.Digits = append(l.Digits, spread(main[6:11], 50)...)
		l.Digits = append(l.Digits, placed{s: main[11:], x: 99.5})
	case ean8:
		if main, p = withCheck(main, 7, same); p != "" {
			return nil, p
		}
		l.DefaultHeight = 55
		l.Quiet = [2]int{7, 7}
		b := appendWidths(nil, "111", true)
		for i := range 4 {
			b = appendDigit(b, main[i], 'L')
		}
		b = appendWidths(b, "11111", false)
		for i := 4; i < 8; i++ {
			b = appendDigit(b, main[i], 'R')
		}
		l.Bars = appendWidths(b, "111", true)
		l.Long = longAt(67, 0, 3, 31, 36, 64, 67)
		l.Digits = append(spread(main[:4], 3), spread(main[4:], 36)...)
	case upcE:
		if len(main) == 6 {
			main = "0" + main
		}
		if len(main) < 7 {
			return nil, ProblemLength
		}
		if main[0] != '0' && main[0] != '1' {
			return nil, ProblemCharset
		}
		if main, p = withCheck(main, 7, upceToUPCA); p != "" {
			return nil, p
		}
		l.Quiet = [2]int{9, 7}
		par := upceParity[main[7]-'0']
		b := appendWidths(nil, "111", true)
		for i := range 6 {
			set := par[i]
			if main[0] == '1' {
				set ^= 'L' ^ 'G'
			}
			b = appendDigit(b, main[1+i], set)
		}
		l.Bars = appendWidths(b, "111111", false)
		l.Long = longAt(51, 0, 3, 45, 51)
		l.Digits = append(l.Digits, placed{s: main[:1], x: -4.5})
		l.Digits = append(l.Digits, spread(main[1:7], 3)...)
		l.Digits = append(l.Digits, placed{s: main[7:], x: 54.5})
	}
	l.Data, l.Text = main, main
	if hasAdd {
		l.AddOn = len(l.Bars) + 9
		l.Bars = append(l.Bars, make([]byte, 9)...)
		l.Long = append(l.Long, make([]bool, 9)...)
		l.Bars = appendWidths(l.Bars, "112", true)
		var par string
		if len(add) == 2 {
			par = [4]string{"LL", "LG", "GL", "GG"}[(int(add[0]-'0')*10+int(add[1]-'0'))%4]
		} else {
			sum := 0
			for i := range 5 {
				w := 3
				if i%2 == 1 {
					w = 9
				}
				sum += w * int(add[i]-'0')
			}
			par = addOn5Parity[sum%10]
		}
		for i := range len(add) {
			if i > 0 {
				l.Bars = appendWidths(l.Bars, "11", false)
			}
			start := len(l.Bars)
			l.Bars = appendDigit(l.Bars, add[i], par[i])
			l.Digits = append(l.Digits, placed{s: add[i : i+1], x: float64(start) + 3.5, top: true})
		}
		l.Long = append(l.Long, make([]bool, len(l.Bars)-len(l.Long))...)
		l.Quiet[1] = 5
		l.Data += "+" + add
		l.Text += " " + add
	}
	return l, ""
}

func ean13Modules(d string) []byte {
	par := ean13Parity[d[0]-'0']
	b := appendWidths(nil, "111", true)
	for i := range 6 {
		b = appendDigit(b, d[1+i], par[i])
	}
	b = appendWidths(b, "11111", false)
	for i := 7; i < 13; i++ {
		b = appendDigit(b, d[i], 'R')
	}
	return appendWidths(b, "111", true)
}

// longAt marks the modules in the half-open ranges [from, to) given as pairs.
func longAt(n int, ranges ...int) []bool {
	out := make([]bool, n)
	for i := 0; i+1 < len(ranges); i += 2 {
		for j := ranges[i]; j < ranges[i+1]; j++ {
			out[j] = true
		}
	}
	return out
}

func spread(digits string, from int) []placed {
	out := make([]placed, len(digits))
	for i := range digits {
		out[i] = placed{s: digits[i : i+1], x: float64(from+7*i) + 3.5}
	}
	return out
}
