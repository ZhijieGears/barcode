package ops

import (
	"fmt"

	"github.com/ZhijieGears/barcode/gen"
)

type dmSize struct {
	rows, cols         int
	regionRows         int
	regionCols         int
	data               int
	blockData, blockEC int
}

// ECC 200 symbol attributes, ISO/IEC 16022:2006 table 7: size, data region size, data codewords, and data and
// error correction codewords per interleaved block.
var dmSizes = []dmSize{
	{10, 10, 8, 8, 3, 3, 5},
	{12, 12, 10, 10, 5, 5, 7},
	{14, 14, 12, 12, 8, 8, 10},
	{16, 16, 14, 14, 12, 12, 12},
	{18, 18, 16, 16, 18, 18, 14},
	{20, 20, 18, 18, 22, 22, 18},
	{22, 22, 20, 20, 30, 30, 20},
	{24, 24, 22, 22, 36, 36, 24},
	{26, 26, 24, 24, 44, 44, 28},
	{32, 32, 14, 14, 62, 62, 36},
	{36, 36, 16, 16, 86, 86, 42},
	{40, 40, 18, 18, 114, 114, 48},
	{44, 44, 20, 20, 144, 144, 56},
	{48, 48, 22, 22, 174, 174, 68},
	{52, 52, 24, 24, 204, 102, 42},
	{64, 64, 14, 14, 280, 140, 56},
	{72, 72, 16, 16, 368, 92, 36},
	{80, 80, 18, 18, 456, 114, 48},
	{88, 88, 20, 20, 576, 144, 56},
	{96, 96, 22, 22, 696, 174, 68},
	{104, 104, 24, 24, 816, 136, 56},
	{120, 120, 18, 18, 1050, 175, 68},
	{132, 132, 20, 20, 1304, 163, 62},
	{144, 144, 22, 22, 1558, 156, 62},
	{8, 18, 6, 16, 5, 5, 7},
	{8, 32, 6, 14, 10, 10, 11},
	{12, 26, 10, 24, 16, 16, 14},
	{12, 36, 10, 16, 22, 22, 18},
	{16, 36, 14, 16, 32, 32, 24},
	{16, 48, 14, 22, 49, 49, 28},
}

func (z dmSize) blocks() int { return (z.data + z.blockData - 1) / z.blockData }

func (z dmSize) rect() bool { return z.rows != z.cols }

const (
	dmASCII = iota
	dmC40
	dmText
	dmX12
	dmEDIFACT
	dmBase256
)

// dmVals are up to four C40 or Text values.
type dmVals struct {
	v [4]int
	n int
}

// dmValues gives the C40 (text false) or Text values of a character, ISO/IEC 16022:2006 tables C.1 and C.2.
func dmValues(c int, text bool) dmVals {
	if c == FNC1 {
		return dmVals{v: [4]int{1, 27}, n: 2}
	}
	if c > 127 {
		r := dmValues(c-128, text)
		return dmVals{v: [4]int{1, 30, r.v[0], r.v[1]}, n: 2 + r.n}
	}
	switch {
	case c == ' ':
		return dmVals{v: [4]int{3}, n: 1}
	case c >= '0' && c <= '9':
		return dmVals{v: [4]int{c - '0' + 4}, n: 1}
	case c >= 'A' && c <= 'Z' && !text, c >= 'a' && c <= 'z' && text:
		return dmVals{v: [4]int{c&^0x20 - 'A' + 14}, n: 1}
	case c < 32:
		return dmVals{v: [4]int{0, c}, n: 2}
	case c >= 33 && c <= 47:
		return dmVals{v: [4]int{1, c - 33}, n: 2}
	case c >= 58 && c <= 64:
		return dmVals{v: [4]int{1, c - 58 + 15}, n: 2}
	case c >= 91 && c <= 95:
		return dmVals{v: [4]int{1, c - 91 + 22}, n: 2}
	case c >= 'a' && c <= 'z':
		return dmVals{v: [4]int{2, c - 'a' + 1}, n: 2}
	case c >= 'A' && c <= 'Z':
		return dmVals{v: [4]int{2, c - 'A' + 1}, n: 2}
	case c == 96:
		return dmVals{v: [4]int{2, 0}, n: 2}
	}
	return dmVals{v: [4]int{2, c - 123 + 27}, n: 2}
}

func dmX12Value(c int) int {
	switch {
	case c == 13:
		return 0
	case c == '*':
		return 1
	case c == '>':
		return 2
	case c == ' ':
		return 3
	case c >= '0' && c <= '9':
		return c - '0' + 4
	case c >= 'A' && c <= 'Z':
		return c - 'A' + 14
	}
	return -1
}

// dmState is an encodation mode with the values of a C40, Text or X12 triplet, or the EDIFACT sextets of a
// codeword triple, written so far.
type dmState struct{ mode, pending int }

func dmStateIndex(s dmState) int {
	switch s.mode {
	case dmASCII:
		return 0
	case dmC40, dmText, dmX12:
		return 1 + (s.mode-dmC40)*3 + s.pending
	case dmEDIFACT:
		return 10 + s.pending
	}
	return 14
}

var dmStates = func() []dmState {
	var out []dmState
	out = append(out, dmState{dmASCII, 0})
	for m := dmC40; m <= dmX12; m++ {
		for p := range 3 {
			out = append(out, dmState{m, p})
		}
	}
	for p := range 4 {
		out = append(out, dmState{dmEDIFACT, p})
	}
	return append(out, dmState{dmBase256, 0})
}()

// dmStep is a latch or unlatch (no character), a character, or an ASCII digit pair, from the state prev.
type dmStep struct{ prev, kind uint8 }

func dmPrev(s int) uint8 { return uint8(s) } //nolint:gosec // fewer than 256 states

const (
	dmStepLatch = iota
	dmStepOne
	dmStepPair
)

// dmEncodation chooses the encodation of the fewest codewords by dynamic programming over the position and the
// state: ASCII (digit pairs, upper shift), C40, Text and X12 in triplets that end before an unlatch, EDIFACT
// ending with its unlatch in the last sextet of a triple, and Base256 with a one-codeword length (two when longer than 249).
func dmEncodation(data []int, offset int) []dmEnding {
	const inf = 1 << 30
	n := len(data)
	ns := len(dmStates)
	cost := make([]int, (n+1)*ns)
	from := make([]dmStep, (n+1)*ns)
	for i := range cost {
		cost[i] = inf
	}
	cost[0] = 0
	relax := func(i, s, c int, st dmStep) {
		if c < cost[i*ns+s] {
			cost[i*ns+s] = c
			from[i*ns+s] = st
		}
	}
	for i := 0; i <= n; i++ {
		for s, st := range dmStates {
			c := cost[i*ns+s]
			if c >= inf || s == 0 {
				continue
			}
			switch st.mode {
			case dmC40, dmText, dmX12:
				if st.pending == 0 {
					relax(i, 0, c+1, dmStep{dmPrev(s), dmStepLatch})
				}
			case dmEDIFACT:
				if st.pending == 3 {
					relax(i, 0, c+3, dmStep{dmPrev(s), dmStepLatch})
				}
			case dmBase256:
				relax(i, 0, c, dmStep{dmPrev(s), dmStepLatch})
			}
		}
		if a := cost[i*ns]; a < inf {
			relax(i, 1, a+1, dmStep{dmPrev(0), dmStepLatch})
			relax(i, 4, a+1, dmStep{dmPrev(0), dmStepLatch})
			relax(i, 7, a+1, dmStep{dmPrev(0), dmStepLatch})
			relax(i, 10, a+1, dmStep{dmPrev(0), dmStepLatch})
			relax(i, 14, a+2, dmStep{dmPrev(0), dmStepLatch})
		}
		if i == n {
			break
		}
		ch := data[i]
		for s, st := range dmStates {
			c := cost[i*ns+s]
			if c >= inf {
				continue
			}
			switch st.mode {
			case dmASCII:
				switch {
				case i+1 < n && ch >= '0' && ch <= '9' && data[i+1] >= '0' && data[i+1] <= '9':
					relax(i+2, s, c+1, dmStep{dmPrev(s), dmStepPair})
					relax(i+1, s, c+1, dmStep{dmPrev(s), dmStepOne})
				case ch > 127:
					relax(i+1, s, c+2, dmStep{dmPrev(s), dmStepOne})
				default:
					relax(i+1, s, c+1, dmStep{dmPrev(s), dmStepOne})
				}
			case dmC40, dmText:
				k := dmValues(ch, st.mode == dmText).n
				t := st.pending + k
				relax(i+1, dmStateIndex(dmState{st.mode, t % 3}), c+2*(t/3), dmStep{dmPrev(s), dmStepOne})
			case dmX12:
				if ch >= 0 && dmX12Value(ch) >= 0 {
					t := st.pending + 1
					relax(i+1, dmStateIndex(dmState{st.mode, t % 3}), c+2*(t/3), dmStep{dmPrev(s), dmStepOne})
				}
			case dmEDIFACT:
				if ch >= 32 && ch <= 94 {
					t := st.pending + 1
					relax(i+1, dmStateIndex(dmState{st.mode, t % 4}), c+3*(t/4), dmStep{dmPrev(s), dmStepOne})
				}
			case dmBase256:
				if ch >= 0 {
					relax(i+1, s, c+1, dmStep{dmPrev(s), dmStepOne})
				}
			}
		}
	}
	var out []dmEnding
	for _, e := range []struct{ state, pad int }{{0, 0}, {1, 0}, {4, 0}, {7, 0}, {10, 0}, {3, 1}, {6, 1}} {
		if cost[n*ns+e.state] < inf {
			out = append(out, dmEnding{words: dmEmit(data, offset, from, e.state, e.pad == 1), open: e.state != 0})
		}
	}
	return out
}

// dmEnding is an encodation of the data; an open one ends in C40, Text, X12 or EDIFACT without the unlatch and
// is only valid when it fills the symbol exactly.
type dmEnding struct {
	words []int
	open  bool
}

func dmEmit(data []int, offset int, from []dmStep, end int, pad bool) []int {
	ns := len(dmStates)
	type event struct {
		step       dmStep
		state, pos int
	}
	var events []event
	for i, s := len(data), end; i > 0 || s != 0; {
		st := from[i*ns+s]
		i -= int(st.kind)
		events = append(events, event{st, s, i})
		s = int(st.prev)
	}
	var out []int
	var vals []int
	edi := &bitWriter{}
	var b256 []int
	var b256At []int
	for k := len(events) - 1; k >= 0; k-- {
		st, to := events[k].step, dmStates[events[k].state]
		from := dmStates[st.prev]
		if st.kind == dmStepLatch {
			switch {
			case from.mode == dmASCII:
				out = append(out, [6]int{0, 230, 239, 238, 240, 231}[to.mode])
			case from.mode == dmEDIFACT:
				edi.put(31, 6)
				if r := edi.len() % 8; r != 0 {
					edi.put(0, 8-r)
				}
				out = append(out, edi.bytes()...)
				edi = &bitWriter{}
			case from.mode == dmBase256:
				b256At = append(b256At, len(out))
				if l := len(b256); l > 249 {
					out = append(out, l/250+249, l%250)
				} else {
					out = append(out, l)
				}
				out = append(out, b256...)
				b256At = append(b256At, len(out))
				b256 = nil
			default:
				out = append(out, 254)
			}
			continue
		}
		pos := events[k].pos
		ch := data[pos]
		switch from.mode {
		case dmASCII:
			switch {
			case st.kind == dmStepPair:
				out = append(out, 130+(ch-'0')*10+data[pos+1]-'0')
			case ch == FNC1:
				out = append(out, 232)
			case ch > 127:
				out = append(out, 235, ch-127)
			default:
				out = append(out, ch+1)
			}
		case dmC40, dmText, dmX12:
			if from.mode == dmX12 {
				vals = append(vals, dmX12Value(ch))
			} else {
				r := dmValues(ch, from.mode == dmText)
				vals = append(vals, r.v[:r.n]...)
			}
			for len(vals) >= 3 {
				v := 1600*vals[0] + 40*vals[1] + vals[2] + 1
				out = append(out, v/256, v%256)
				vals = vals[3:]
			}
		case dmEDIFACT:
			edi.put(ch&63, 6)
		case dmBase256:
			b256 = append(b256, ch)
		}
	}
	if pad {
		vals = append(vals, 0)
		v := 1600*vals[0] + 40*vals[1] + vals[2] + 1
		out = append(out, v/256, v%256)
	}
	for k := 0; k+1 < len(b256At); k += 2 {
		for p := b256At[k]; p < b256At[k+1]; p++ {
			r := 149*(offset+p+1)%255 + 1
			out[p] = (out[p] + r) % 256
		}
	}
	return out
}

func dmECIWords(eci int) []int {
	switch {
	case eci <= 126:
		return []int{241, eci + 1}
	case eci <= 16382:
		return []int{241, (eci-127)/254 + 128, (eci-127)%254 + 1}
	}
	return []int{241, (eci-16383)/64516 + 192, (eci-16383)/254%254 + 1, (eci-16383)%254 + 1}
}

func encodeDataMatrix(p payload, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	var words []int
	data := p.data
	if p.eci >= 0 {
		words = append(words, dmECIWords(p.eci)...)
	}
	if p.gs1 {
		words = append(words, 232)
		data = data[1:]
	}
	endings := dmEncodation(data, len(words))
	fits := func(z dmSize) []int {
		var best []int
		for _, e := range endings {
			if (e.open && len(e.words) == z.data-len(words)) || (!e.open && len(e.words) <= z.data-len(words)) {
				if best == nil || len(e.words) < len(best) {
					best = e.words
				}
			}
		}
		return best
	}
	size := -1
	var body []int
	if o.Size != "" {
		size, _ = parseSize(kindDataMatrix, o.Size)
		body = fits(dmSizes[size])
	} else {
		for i, z := range dmSizes {
			if z.rect() != o.Rectangle || (size >= 0 && z.data >= dmSizes[size].data) {
				continue
			}
			if b := fits(z); b != nil {
				size, body = i, b
			}
		}
	}
	if body == nil {
		return nil, ProblemCapacity
	}
	words = append(words, body...)
	z := dmSizes[size]
	if len(words) < z.data {
		words = append(words, 129)
		for len(words) < z.data {
			r := 149*(len(words)+1)%253 + 1
			v := 129 + r
			if v > 254 {
				v -= 254
			}
			words = append(words, v)
		}
	}
	blocks := z.blocks()
	all := make([]int, z.data+blocks*z.blockEC)
	copy(all, words)
	blockOf := make([]int, len(all))
	for b := range blocks {
		var d []int
		for i := b; i < z.data; i += blocks {
			d = append(d, words[i])
			blockOf[i] = b
		}
		ec := gfDM.rsEncode(d, z.blockEC, 1)
		for k, v := range ec {
			all[z.data+b+k*blocks] = v
			blockOf[z.data+b+k*blocks] = b
		}
	}
	budget := make([]int, blocks)
	for b := range budget {
		budget[b] = z.blockEC / 2
	}
	m := dmMatrix(z, all)
	m.Quiet = 1
	m.Size, m.ECI = fmt.Sprintf("%dx%d", z.rows, z.cols), p.eci
	m.BlockOf, m.Budget = blockOf, budget
	return m, ""
}

// dmMatrix places the codewords by the algorithm of ISO/IEC 16022:2006 annex F and adds the finder and alignment
// patterns around each data region.
func dmMatrix(z dmSize, words []int) *Matrix {
	hr, vr := z.rows/(z.regionRows+2), z.cols/(z.regionCols+2)
	nr, nc := hr*z.regionRows, vr*z.regionCols
	bits := make([]int8, nr*nc)
	owner := make([]int32, nr*nc)
	for i := range bits {
		bits[i] = -1
		owner[i] = -1
	}
	module := func(r, c, pos, bit int) {
		if r < 0 {
			r += nr
			c += 4 - (nr+4)%8
		}
		if c < 0 {
			c += nc
			r += 4 - (nc+4)%8
		}
		bits[r*nc+c] = int8(words[pos] >> (8 - bit) & 1) //nolint:gosec // a bit
		owner[r*nc+c] = int32(pos)                       //nolint:gosec // at most 2178 codewords
	}
	utah := func(r, c, pos int) {
		module(r-2, c-2, pos, 1)
		module(r-2, c-1, pos, 2)
		module(r-1, c-2, pos, 3)
		module(r-1, c-1, pos, 4)
		module(r-1, c, pos, 5)
		module(r, c-2, pos, 6)
		module(r, c-1, pos, 7)
		module(r, c, pos, 8)
	}
	corner := func(pos int, cells [8][2]int) {
		for k, rc := range cells {
			module(rc[0], rc[1], pos, k+1)
		}
	}
	pos, r, c := 0, 4, 0
	for r < nr || c < nc {
		if r == nr && c == 0 {
			corner(pos, [8][2]int{{nr - 1, 0}, {nr - 1, 1}, {nr - 1, 2}, {0, nc - 2}, {0, nc - 1}, {1, nc - 1}, {2, nc - 1}, {3, nc - 1}})
			pos++
		}
		if r == nr-2 && c == 0 && nc%4 != 0 {
			corner(pos, [8][2]int{{nr - 3, 0}, {nr - 2, 0}, {nr - 1, 0}, {0, nc - 4}, {0, nc - 3}, {0, nc - 2}, {0, nc - 1}, {1, nc - 1}})
			pos++
		}
		if r == nr-2 && c == 0 && nc%8 == 4 {
			corner(pos, [8][2]int{{nr - 3, 0}, {nr - 2, 0}, {nr - 1, 0}, {0, nc - 2}, {0, nc - 1}, {1, nc - 1}, {2, nc - 1}, {3, nc - 1}})
			pos++
		}
		if r == nr+4 && c == 2 && nc%8 == 0 {
			corner(pos, [8][2]int{{nr - 1, 0}, {nr - 1, nc - 1}, {0, nc - 3}, {0, nc - 2}, {0, nc - 1}, {1, nc - 3}, {1, nc - 2}, {1, nc - 1}})
			pos++
		}
		for {
			if r < nr && c >= 0 && bits[r*nc+c] < 0 {
				utah(r, c, pos)
				pos++
			}
			r -= 2
			c += 2
			if r < 0 || c >= nc {
				break
			}
		}
		r++
		c += 3
		for {
			if r >= 0 && c < nc && bits[r*nc+c] < 0 {
				utah(r, c, pos)
				pos++
			}
			r += 2
			c -= 2
			if r >= nr || c < 0 {
				break
			}
		}
		r += 3
		c++
	}
	if bits[nr*nc-1] < 0 {
		bits[nr*nc-1], bits[(nr-2)*nc+nc-2] = 1, 1
		bits[nr*nc-2], bits[(nr-1)*nc-1] = 0, 0
	}
	m := newMatrix(z.rows, z.cols)
	for rr := range z.rows {
		for cc := range z.cols {
			ry, ri := rr/(z.regionRows+2), rr%(z.regionRows+2)
			cx, ci := cc/(z.regionCols+2), cc%(z.regionCols+2)
			switch {
			case ri == z.regionRows+1 || ci == 0:
				m.set(rr, cc, true)
			case ri == 0:
				m.set(rr, cc, ci%2 == 0)
			case ci == z.regionCols+1:
				m.set(rr, cc, ri%2 == 1)
			default:
				k := (ry*z.regionRows+ri-1)*nc + cx*z.regionCols + ci - 1
				m.Dark[rr*z.cols+cc] = bits[k] == 1
				m.Owner[rr*z.cols+cc] = owner[k]
			}
		}
	}
	return m
}
