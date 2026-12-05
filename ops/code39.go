package ops

import (
	"strings"

	"github.com/ZhijieGears/barcode/gen"
)

const code39Chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%"

// Wide elements of the Code 39 characters in code39Chars order and of "*", the first of 9 bits being the first bar,
// ISO/IEC 16388 table 1.
var code39Wide = [44]uint16{
	0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064,
	0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C,
	0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016,
	0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4, 0x0A8,
	0x0A2, 0x08A, 0x02A, 0x094,
}

// Full ASCII Code 39 pairs for ASCII 0 to 127, ISO/IEC 16388 annex F table F.1.
var code39FullASCII = func() [128]string {
	var t [128]string
	for c := range 128 {
		switch {
		case c == 0:
			t[c] = "%U"
		case c <= 26:
			t[c] = "$" + string(rune('A'+c-1))
		case c <= 31:
			t[c] = "%" + string(rune('A'+c-27))
		case c == ' ' || c == '-' || c == '.' || (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z'):
			t[c] = string(rune(c))
		case c >= '!' && c <= '/':
			t[c] = "/" + string(rune('A'+c-'!'))
		case c == ':':
			t[c] = "/Z"
		case c >= ';' && c <= '?':
			t[c] = "%" + string(rune('F'+c-';'))
		case c == '@':
			t[c] = "%V"
		case c >= '[' && c <= '_':
			t[c] = "%" + string(rune('K'+c-'['))
		case c == '`':
			t[c] = "%W"
		case c >= 'a' && c <= 'z':
			t[c] = "+" + string(rune('A'+c-'a'))
		case c >= '{' && c <= 127:
			t[c] = "%" + string(rune('P'+c-'{'))
		}
	}
	return t
}()

// code39Wide3 is the width of a wide element of Code 39 and ITF in modules (ISO/IEC 16388 and 16390 allow 2 to 3
// times the narrow element).
const code39Wide3 = 3

func appendWideNarrow(b []byte, wide uint16, n int, bar bool) []byte {
	for i := n - 1; i >= 0; i-- {
		w := 1
		if wide>>i&1 == 1 {
			w = code39Wide3
		}
		v := byte(0)
		if bar {
			v = 1
		}
		for range w {
			b = append(b, v)
		}
		bar = !bar
	}
	return b
}

func encodeCode39(v string, full, check bool) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	data := v
	if full {
		var sb strings.Builder
		for i := 0; i < len(v); i++ {
			if v[i] >= 128 {
				return nil, ProblemCharset
			}
			sb.WriteString(code39FullASCII[v[i]])
		}
		data = sb.String()
	} else if strings.IndexFunc(v, func(r rune) bool { return !strings.ContainsRune(code39Chars, r) }) >= 0 {
		return nil, ProblemCharset
	}
	text := v
	if check {
		sum := 0
		for i := 0; i < len(data); i++ {
			sum += strings.IndexByte(code39Chars, data[i])
		}
		c := code39Chars[sum%43]
		data += string(c)
		text += string(c)
	}
	b := appendWideNarrow(nil, code39Wide[43], 9, true)
	for i := 0; i < len(data); i++ {
		b = append(b, 0)
		b = appendWideNarrow(b, code39Wide[strings.IndexByte(code39Chars, data[i])], 9, true)
	}
	b = append(b, 0)
	b = appendWideNarrow(b, code39Wide[43], 9, true)
	out := v
	if check {
		out = text
	}
	return &Linear{Bars: b, Quiet: [2]int{10, 10}, Data: out, Text: printable(text)}, ""
}

// Wide elements of the ITF digits, first bit first, ISO/IEC 16390 table 1.
var itfWide = [10]uint16{0x06, 0x11, 0x09, 0x18, 0x05, 0x14, 0x0C, 0x03, 0x12, 0x0A}

func itfModules(d string) []byte {
	b := appendWidths(nil, "1111", true)
	for i := 0; i+1 < len(d); i += 2 {
		bars, spaces := itfWide[d[i]-'0'], itfWide[d[i+1]-'0']
		for k := 4; k >= 0; k-- {
			b = appendWideNarrow(b, bars>>k&1, 1, true)
			b = appendWideNarrow(b, spaces>>k&1, 1, false)
		}
	}
	b = appendWideNarrow(b, 1, 1, true)
	return appendWidths(b, "11", false)
}

func encodeITF(v string, check bool) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	if !allDigits(v) {
		return nil, ProblemCharset
	}
	d := v
	if check {
		d += string(gtinCheck(v))
	}
	if len(d)%2 == 1 {
		return nil, ProblemLength
	}
	return &Linear{Bars: itfModules(d), Quiet: [2]int{10, 10}, Data: d, Text: d}, ""
}

// GS1 General Specifications 24.0, ITF-14: it has a quiet zone of 10 modules and a bearer bar frame;
// its recommended width is 4.8 mm at the 1.016 mm module, about 5 modules.
const itf14Bearer = 5

func encodeITF14(v string) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	if !allDigits(v) {
		return nil, ProblemCharset
	}
	d, p := withCheck(v, 13, same)
	if p != "" {
		return nil, p
	}
	return &Linear{Bars: itfModules(d), Quiet: [2]int{10, 10}, Data: d, Text: d, Bearer: itf14Bearer}, ""
}
