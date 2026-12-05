package ops

import (
	"strings"

	"github.com/ZhijieGears/barcode/gen"
)

// Bar and space widths of the Code 128 symbol characters 0 to 106 (106 is the stop pattern), ISO/IEC 15417 table 1.
var code128Patterns = [107]string{
	"212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213",
	"221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132",
	"221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211",
	"212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313",
	"231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331",
	"231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111",
	"314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214",
	"112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111",
	"111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
	"214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141",
	"114131", "311141", "411131", "211412", "211214", "211232", "2331112",
}

const (
	setA = iota
	setB
	setC
)

const (
	c128Shift  = 98
	c128CodeC  = 99
	c128FNC1   = 102
	c128StartA = 103
	c128Stop   = 106
)

func c128CodeTo(from, to int) int {
	switch to {
	case setA:
		return 101
	case setB:
		return 100
	}
	return c128CodeC
}

func c128FNC4(set int) int {
	if set == setA {
		return 101
	}
	return 100
}

// c128Value is the value of an ASCII character in code set A or B, or -1.
func c128Value(c int, set int) int {
	switch {
	case set == setA && c < 32:
		return c + 64
	case set == setA && c < 96:
		return c - 32
	case set == setB && c >= 32 && c < 128:
		return c - 32
	}
	return -1
}

type c128Step struct {
	set   int
	shift bool
	n     int
}

// code128Codewords chooses the fewest symbol characters for data (bytes 0 to 255 and FNC1) by dynamic programming
// over the position and the code set, and returns them from the start character to the check character.
func code128Codewords(data []int) []int {
	const inf = 1 << 30
	n := len(data)
	cost := make([][3]int, n+1)
	from := make([][3]struct {
		prev int
		step c128Step
	}, n+1)
	for i := range cost {
		cost[i] = [3]int{inf, inf, inf}
	}
	for s := range 3 {
		cost[0][s] = 1
		from[0][s].prev = -1
	}
	relax := func(i, s, c int, prev int, st c128Step) {
		if c < cost[i][s] {
			cost[i][s] = c
			from[i][s].prev = prev
			from[i][s].step = st
		}
	}
	for i := 0; i <= n; i++ {
		if i > 0 {
			for s := range 3 {
				for t := range 3 {
					if t != s && cost[i][t]+1 < cost[i][s] {
						relax(i, s, cost[i][t]+1, t, c128Step{set: s})
					}
				}
			}
		}
		if i == n {
			break
		}
		c := data[i]
		for s := range 3 {
			base := cost[i][s]
			if base == inf {
				continue
			}
			if s == setC {
				switch {
				case c == FNC1:
					relax(i+1, s, base+1, s, c128Step{set: s, n: 1})
				case i+1 < n && c >= '0' && c <= '9' && data[i+1] >= '0' && data[i+1] <= '9':
					relax(i+2, s, base+1, s, c128Step{set: s, n: 2})
				}
				continue
			}
			if c == FNC1 {
				relax(i+1, s, base+1, s, c128Step{set: s, n: 1})
				continue
			}
			extra := 0
			if c >= 128 {
				extra = 1
			}
			if c128Value(c&127, s) >= 0 {
				relax(i+1, s, base+1+extra, s, c128Step{set: s, n: 1})
			} else if c < 128 {
				relax(i+1, s, base+2, s, c128Step{set: s, shift: true, n: 1})
			}
		}
	}
	end := setA
	for s := range 3 {
		if cost[n][s] < cost[n][end] {
			end = s
		}
	}
	var steps []c128Step
	i, s := n, end
	for i > 0 || from[i][s].prev >= 0 {
		f := from[i][s]
		if f.step.n == 0 {
			steps = append(steps, f.step)
			s = f.prev
			continue
		}
		steps = append(steps, f.step)
		i -= f.step.n
		s = f.prev
	}
	cws := []int{c128StartA + s}
	cur := s
	pos := 0
	for k := len(steps) - 1; k >= 0; k-- {
		st := steps[k]
		if st.n == 0 {
			cws = append(cws, c128CodeTo(cur, st.set))
			cur = st.set
			continue
		}
		c := data[pos]
		switch {
		case c == FNC1:
			cws = append(cws, c128FNC1)
		case cur == setC:
			cws = append(cws, int(c-'0')*10+int(data[pos+1]-'0'))
		case st.shift:
			cws = append(cws, c128Shift, c128Value(c, 1-cur))
		default:
			if c >= 128 {
				cws = append(cws, c128FNC4(cur))
			}
			cws = append(cws, c128Value(c&127, cur))
		}
		pos += st.n
	}
	sum := cws[0]
	for k := 1; k < len(cws); k++ {
		sum += k * cws[k]
	}
	return append(cws, sum%103)
}

func code128Modules(cws []int) []byte {
	var b []byte
	for _, cw := range append(cws, c128Stop) {
		b = appendWidths(b, code128Patterns[cw], true)
	}
	return b
}

// appendWidths appends elements of the given widths, alternating dark and light from dark when bar is true.
func appendWidths(b []byte, widths string, bar bool) []byte {
	for _, w := range widths {
		v := byte(0)
		if bar {
			v = 1
		}
		for range int(w - '0') {
			b = append(b, v)
		}
		bar = !bar
	}
	return b
}

func encodeCode128(v string) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	var data []int
	for _, r := range v {
		if r > 0xff {
			return nil, ProblemCharset
		}
		data = append(data, int(r))
	}
	return &Linear{
		Bars: code128Modules(code128Codewords(data)), Quiet: [2]int{10, 10}, Data: v, Text: printable(v),
	}, ""
}

// GS1 General Specifications 24.0 section 5.4.1: at most 48 data characters, FNC1 separators counted.
const gs1128MaxData = 48

func encodeGS1128(v string) (*Linear, gen.ValueProblem) {
	if v == "" {
		return nil, ProblemEmpty
	}
	data, es, p := gs1Data(v)
	if p != "" {
		return nil, p
	}
	if len(data)-1 > gs1128MaxData {
		return nil, ProblemLength
	}
	return &Linear{
		Bars: code128Modules(code128Codewords(data)), Quiet: [2]int{10, 10}, Data: es,
		Text: strings.ReplaceAll(v, `\(`, "("),
	}, ""
}

func printable(v string) string {
	return strings.Map(func(r rune) rune {
		if r < 32 || r == 127 || (r >= 0x80 && r < 0xa0) {
			return ' '
		}
		return r
	}, v)
}
