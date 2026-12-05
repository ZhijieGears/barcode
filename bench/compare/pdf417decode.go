package compare

import (
	"math/big"
	"strings"
	"sync"

	"github.com/ZhijieGears/barcode/bench/zint"
)

// Codewords by cluster (0, 1, 2 for 0, 3, 6) and 17-module pattern, from Zint's table.
var pdfCodewords = sync.OnceValue(func() [3]map[uint32]int {
	var t [3]map[uint32]int
	for c := range 3 {
		t[c] = map[uint32]int{}
		for w := range 929 {
			t[c][uint32(zint.PDF417Pattern(c*929+w))<<1] = w
		}
	}
	return t
})

// decodePDF417 reads the codewords of each row (a row drawn several modules high counts once), checks the error correction (every syndrome over the field of 929
// is zero, ISO/IEC 15438:2015 section 5.10) and decodes text, byte and numeric compaction.
func decodePDF417(drawn []string) string {
	t := pdfCodewords()
	var rows []string
	for i, r := range drawn {
		if i == 0 || r != drawn[i-1] {
			rows = append(rows, r)
		}
	}
	var all []int
	cols := (len(rows[0]) - 69) / 17
	if cols < 1 || len(rows) < 3 {
		return ""
	}
	var level int
	for r, row := range rows {
		if len(row) != 17*cols+69 {
			return ""
		}
		var words []int
		for k := range cols + 2 {
			var p uint32
			for _, ch := range row[17+17*k : 34+17*k] {
				p = p<<1 | uint32(ch-'0')
			}
			w, ok := t[r%3][p]
			if !ok {
				return ""
			}
			words = append(words, w)
		}
		if r == 1 {
			level = (words[0]%30 - (len(rows)-1)%3) / 3
		}
		all = append(all, words[1:cols+1]...)
	}
	k := 2 << level
	for j := 1; j <= k; j++ {
		root, x, s := 1, 1, 0
		for range j {
			root = root * 3 % 929
		}
		for i := len(all) - 1; i >= 0; i-- {
			s = (s + all[i]*x) % 929
			x = x * root % 929
		}
		if s != 0 {
			return ""
		}
	}
	n := all[0]
	if n < 1 || n > len(all)-k {
		return ""
	}
	return pdfText(all[1:n])
}

func pdfText(words []int) string {
	var out []byte
	sub, shift := 0, -1
	const (
		alpha = iota
		lower
		mixed
		punct
	)
	textValue := func(v int) {
		cur := sub
		if shift >= 0 {
			cur = shift
			shift = -1
		}
		switch {
		case cur == alpha && v < 26:
			out = append(out, byte('A'+v))
		case cur == lower && v < 26:
			out = append(out, byte('a'+v))
		case cur != punct && v == 26:
			out = append(out, ' ')
		case cur == mixed && v < 25:
			out = append(out, "0123456789&\r\t,:#-.$/+%*=^"[v])
		case cur == punct && v < 29:
			out = append(out, ";<>@[\\]_`~!\r\t,:\n-.$/\"|*()?{}'"[v])
		case cur == alpha && v == 27, cur == mixed && v == 27:
			sub = lower
		case cur == alpha && v == 28, cur == lower && v == 28:
			sub = mixed
		case cur == lower && v == 27:
			shift = alpha
		case cur == mixed && v == 25:
			sub = punct
		case cur == mixed && v == 28, cur == punct && v == 29:
			sub = alpha
		case v == 29:
			shift = punct
		}
	}
	mode, eci := 900, -1
	for i := 0; i < len(words); i++ {
		w := words[i]
		switch {
		case w == 900:
			mode, sub, shift = 900, alpha, -1
		case w == 901 || w == 924:
			mode = w
		case w == 902:
			mode = 902
		case w == 913 && i+1 < len(words):
			i++
			out = append(out, byte(words[i])) //nolint:gosec // a byte
		case w == 927 && i+1 < len(words):
			i++
			eci = words[i]
		case w == 926:
			i += 2
		case w == 925:
			i++
		case mode == 900:
			textValue(w / 30)
			textValue(w % 30)
		case mode == 901 || mode == 924:
			end := i
			for end < len(words) && words[end] < 900 {
				end++
			}
			for ; i+5 <= end && (i+5 < end || mode == 924); i += 5 {
				v := 0
				for _, x := range words[i : i+5] {
					v = v*900 + x
				}
				for s := 40; s >= 0; s -= 8 {
					out = append(out, byte(v>>s)) //nolint:gosec // a byte
				}
			}
			for ; i < end; i++ {
				out = append(out, byte(words[i])) //nolint:gosec // a byte
			}
			i--
		case mode == 902:
			end := i
			for end < len(words) && words[end] < 900 {
				end++
			}
			for i < end {
				g := min(end-i, 15)
				v := new(big.Int)
				for _, x := range words[i : i+g] {
					v.Mul(v, big.NewInt(900))
					v.Add(v, big.NewInt(int64(x)))
				}
				out = append(out, strings.TrimPrefix(v.String(), "1")...)
				i += g
			}
			i--
		}
	}
	if eci == 26 {
		return string(out)
	}
	r := make([]rune, len(out))
	for i, b := range out {
		r[i] = rune(b)
	}
	return string(r)
}
