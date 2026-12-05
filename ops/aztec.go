package ops

import (
	"slices"
	"strconv"

	"github.com/ZhijieGears/barcode/gen"
)

const (
	azUpper = iota
	azLower
	azMixed
	azPunct
	azDigit
)

type azBits struct{ v, n int }

// Mode latches, ISO/IEC 24778:2008 table 2: the shortest sequence from each mode to each other.
var azLatch = [5][5][]azBits{
	azUpper: {azLower: {{28, 5}}, azMixed: {{29, 5}}, azPunct: {{29, 5}, {30, 5}}, azDigit: {{30, 5}}},
	azLower: {azUpper: {{30, 5}, {14, 4}}, azMixed: {{29, 5}}, azPunct: {{29, 5}, {30, 5}}, azDigit: {{30, 5}}},
	azMixed: {azUpper: {{29, 5}}, azLower: {{28, 5}}, azPunct: {{30, 5}}, azDigit: {{29, 5}, {30, 5}}},
	azPunct: {azUpper: {{31, 5}}, azLower: {{31, 5}, {28, 5}}, azMixed: {{31, 5}, {29, 5}}, azDigit: {{31, 5}, {30, 5}}},
	azDigit: {azUpper: {{14, 4}}, azLower: {{14, 4}, {28, 5}}, azMixed: {{14, 4}, {29, 5}}, azDigit: {}, azPunct: {{14, 4}, {29, 5}, {30, 5}}},
}

// Mixed mode characters by value from 1, ISO/IEC 24778:2008 table 2.
var azMixedChars = []int{' ', 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 27, 28, 29, 30, 31, '@', '\\', '^', '_', '`', '|', '~', 127}

// Punctuation mode characters by value from 6; values 1 to 5 are CR and the pairs CR LF, ". ", ", ", ": ".
const azPunctChars = "!\"#$%&'()*+,-./:;<=>?[]{}"

func azValue(mode, c int) int {
	switch mode {
	case azUpper:
		if c >= 'A' && c <= 'Z' {
			return c - 'A' + 2
		}
		if c == ' ' {
			return 1
		}
	case azLower:
		if c >= 'a' && c <= 'z' {
			return c - 'a' + 2
		}
		if c == ' ' {
			return 1
		}
	case azDigit:
		switch {
		case c >= '0' && c <= '9':
			return c - '0' + 2
		case c == ' ':
			return 1
		case c == ',':
			return 12
		case c == '.':
			return 13
		}
	case azMixed:
		for i, m := range azMixedChars {
			if m == c {
				return i + 1
			}
		}
	case azPunct:
		if c == '\r' {
			return 1
		}
		for i := 0; i < len(azPunctChars); i++ {
			if int(azPunctChars[i]) == c {
				return i + 6
			}
		}
	}
	return -1
}

func azPair(a, b int) int {
	switch {
	case a == '\r' && b == '\n':
		return 2
	case a == '.' && b == ' ':
		return 3
	case a == ',' && b == ' ':
		return 4
	case a == ':' && b == ' ':
		return 5
	}
	return -1
}

func azWidth(mode int) int {
	if mode == azDigit {
		return 4
	}
	return 5
}

// Binary shift states: the mode to return to (upper, lower or mixed) and the bytes so far, 1 to 31 or 32 for more.
const (
	azBinary = 5
	azStates = azBinary + 3*32
)

func azBinState(base, k int) int { return azBinary + base*32 + k - 1 }

// Moves of the encodation: from a mode, a character after the latch to mode t (azChar+t), a two-character
// punctuation pair after a latch or a shift, one punctuation or upper case character after a shift, FNC1 as FLG(0),
// the first byte of a binary shift and each byte after it, and the end of a binary shift.
const (
	azExit       = 0
	azChar       = 1
	azPairLatch  = 6
	azPairShift  = 7
	azPunctShift = 8
	azUpperShift = 9
	azFNC1       = 10
	azBinStart   = 11
	azBinNext    = 12
)

func azConsumed(kind int) int {
	switch kind {
	case azExit:
		return 0
	case azPairLatch, azPairShift:
		return 2
	}
	return 1
}

// azMove appends the bits of a move from state s at position i to dst and gives the state after it; ok is false
// when the move cannot write the character there.
func azMove(dst []azBits, kind, s int, data []int, i int) (out []azBits, to int, ok bool) {
	c := data[i]
	m := s
	shift := azBits{0, azWidth(m)}
	switch kind {
	case azPairLatch, azPairShift:
		if i+1 >= len(data) || s >= azBinary {
			return dst, 0, false
		}
		v := azPair(c, data[i+1])
		if v < 0 || (kind == azPairShift && m == azPunct) {
			return dst, 0, false
		}
		if kind == azPairShift {
			return append(dst, shift, azBits{v, 5}), m, true
		}
		return append(append(dst, azLatch[m][azPunct]...), azBits{v, 5}), azPunct, true
	case azPunctShift:
		v := azValue(azPunct, c)
		if v < 0 || m == azPunct || s >= azBinary {
			return dst, 0, false
		}
		return append(dst, shift, azBits{v, 5}), m, true
	case azUpperShift:
		v := azValue(azUpper, c)
		if v < 0 || (m != azLower && m != azDigit) {
			return dst, 0, false
		}
		return append(dst, azBits{[5]int{azLower: 28, azDigit: 15}[m], azWidth(m)}, azBits{v, 5}), m, true
	case azFNC1:
		if c != FNC1 || s >= azBinary {
			return dst, 0, false
		}
		if m != azPunct {
			dst = append(dst, shift)
		}
		return append(dst, azBits{0, 5}, azBits{0, 3}), m, true
	case azBinStart:
		if c < 0 || s >= azBinary {
			return dst, 0, false
		}
		base := m
		if m == azPunct || m == azDigit {
			base = azUpper
			dst = append(dst, azLatch[m][azUpper]...)
		}
		return append(dst, azBits{31, 5}, azBits{1, 5}, azBits{c, 8}), azBinState(base, 1), true
	case azBinNext:
		if c < 0 || s < azBinary {
			return dst, 0, false
		}
		k := (s-azBinary)%32 + 1
		base := (s - azBinary) / 32
		if k == 31 {
			dst = append(dst, azBits{0, 11})
		}
		return append(dst, azBits{c, 8}), azBinState(base, min(k+1, 32)), true
	}
	t := kind - azChar
	v := azValue(t, c)
	if v < 0 || s >= azBinary {
		return dst, 0, false
	}
	return append(append(dst, azLatch[m][t]...), azBits{v, azWidth(t)}), t, true
}

type azStep struct{ prev, kind uint8 }

// azEncode chooses the modes, shifts and binary shifts of the fewest bits by dynamic programming over the
// position and the state. The bits a move adds to a binary shift (its length, 11 more bits past 31 bytes) are
// counted where they occur and written when the shift ends.
func azEncode(data []int) []azBits {
	const inf = 1 << 30
	n := len(data)
	cost := make([]int32, (n+1)*azStates)
	from := make([]azStep, (n+1)*azStates)
	for i := range cost {
		cost[i] = inf
	}
	cost[0] = 0
	var buf []azBits
	for i := 0; i <= n; i++ {
		row := cost[i*azStates : (i+1)*azStates]
		for s := azBinary; s < azStates; s++ {
			if base := (s - azBinary) / 32; row[s] < row[base] {
				row[base] = row[s]
				from[i*azStates+base] = azStep{uint8(s), azExit} //nolint:gosec // fewer than 256 states
			}
		}
		if i == n {
			break
		}
		for s := range azStates {
			if row[s] >= inf {
				continue
			}
			for kind := azChar; kind <= azBinNext; kind++ {
				var to int
				var ok bool
				if buf, to, ok = azMove(buf[:0], kind, s, data, i); !ok {
					continue
				}
				w := int32(0)
				for _, b := range buf {
					w += int32(b.n) //nolint:gosec // at most 24 bits
				}
				j := (i+azConsumed(kind))*azStates + to
				if row[s]+w < cost[j] {
					cost[j] = row[s] + w
					from[j] = azStep{uint8(s), uint8(kind)} //nolint:gosec // fewer than 256 states and moves
				}
			}
		}
	}
	end := 0
	for s := 1; s < azStates; s++ {
		if cost[n*azStates+s] < cost[n*azStates+end] {
			end = s
		}
	}
	type move struct{ s, kind, pos int }
	var moves []move
	for i, s := n, end; i > 0 || s != 0; {
		st := from[i*azStates+s]
		i -= azConsumed(int(st.kind))
		moves = append(moves, move{int(st.prev), int(st.kind), i})
		s = int(st.prev)
	}
	var out []azBits
	var run []int
	flush := func() {
		for len(run) > 0 {
			k := min(len(run), 2078)
			if k > 31 {
				out = append(out, azBits{0, 5}, azBits{k - 31, 11})
			} else {
				out = append(out, azBits{k, 5})
			}
			for _, b := range run[:k] {
				out = append(out, azBits{b, 8})
			}
			run = run[k:]
			if len(run) > 0 {
				out = append(out, azBits{31, 5})
			}
		}
	}
	for k := len(moves) - 1; k >= 0; k-- {
		mv := moves[k]
		switch mv.kind {
		case azExit:
			flush()
		case azBinStart:
			if mv.s == azPunct || mv.s == azDigit {
				out = append(out, azLatch[mv.s][azUpper]...)
			}
			out = append(out, azBits{31, 5})
			run = append(run, data[mv.pos])
		case azBinNext:
			run = append(run, data[mv.pos])
		default:
			out, _, _ = azMove(out, mv.kind, mv.s, data, mv.pos)
		}
	}
	flush()
	return out
}

func azWordSize(layers int) int {
	switch {
	case layers <= 2:
		return 6
	case layers <= 8:
		return 8
	case layers <= 22:
		return 10
	}
	return 12
}

func azField(ws int) *galois {
	switch ws {
	case 6:
		return gf64
	case 8:
		return gfDM
	case 10:
		return gf1024
	}
	return gf4096
}

// azStuff splits the bits into words; a word whose first ws-1 bits are all equal gets the complement as its
// last bit and the bit it displaces starts the next word, ISO/IEC 24778:2008 section 7.3.1.2. The last word is
// padded with ones.
func azStuff(bits []byte, ws int) []int {
	var out []int
	mask := 1<<ws - 2
	for i := 0; i < len(bits); {
		w := 0
		for k := range ws - 1 {
			b := byte(1)
			if i+k < len(bits) {
				b = bits[i+k]
			}
			w = w<<1 | int(b)
		}
		w <<= 1
		switch {
		case w&mask == mask:
			i += ws - 1
		case w&mask == 0:
			w |= 1
			i += ws - 1
		default:
			if i+ws-1 < len(bits) {
				w |= int(bits[i+ws-1])
			} else {
				w |= 1
			}
			i += ws
		}
		out = append(out, w)
	}
	return out
}

type azSymbol struct {
	compact bool
	layers  int
}

func (z azSymbol) side() int {
	if z.compact {
		return 11 + 4*z.layers
	}
	base := 14 + 4*z.layers
	return base + 1 + 2*((base/2-1)/15)
}

func (z azSymbol) totalBits() int {
	if z.compact {
		return (88 + 16*z.layers) * z.layers
	}
	return (112 + 16*z.layers) * z.layers
}

// azSymbols are the sizes from the smallest; a compact symbol comes before a full range one of the same side.
var azSymbols = func() []azSymbol {
	var out []azSymbol
	for l := 1; l <= 4; l++ {
		out = append(out, azSymbol{compact: true, layers: l})
	}
	for l := 1; l <= 32; l++ {
		out = append(out, azSymbol{layers: l})
	}
	slices.SortStableFunc(out, func(a, b azSymbol) int { return a.side() - b.side() })
	return out
}()

func encodeAztec(p payload, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	w := &bitWriter{}
	if p.eci >= 0 {
		digits := strconv.Itoa(p.eci)
		w.put(0, 5)
		w.put(0, 5)
		w.put(len(digits), 3)
		for _, d := range digits {
			w.put(int(d-'0')+2, 4)
		}
	}
	for _, b := range azEncode(p.data) {
		w.put(b.v, b.n)
	}
	percent := 23
	if o.ECC != "" {
		percent, _ = strconv.Atoi(o.ECC)
	}
	candidates := azSymbols
	if o.Size != "" {
		l, _ := parseSize(kindAztec, o.Size)
		candidates = []azSymbol{{compact: l < 0, layers: abs(l)}}
	}
	for _, z := range candidates {
		ws := azWordSize(z.layers)
		words := azStuff(w.bits, ws)
		total := z.totalBits() / ws
		limit := 2048
		if z.compact {
			limit = 64
		}
		if len(words) > limit || total-len(words) < (total*percent+99)/100+3 {
			continue
		}
		return azMatrix(z, words, total, p.eci), ""
	}
	return nil, ProblemCapacity
}

// azMatrix places the mode message, the data layers from the inside out, the finder and orientation patterns and
// the reference grid of full range symbols.
func azMatrix(z azSymbol, words []int, total, eci int) *Matrix {
	ws := azWordSize(z.layers)
	ec := azField(ws).rsEncode(words, total-len(words), 1)
	all := append(append([]int{}, words...), ec...)
	pad := z.totalBits() % ws
	bits := make([]byte, pad, z.totalBits())
	for _, v := range all {
		for k := ws - 1; k >= 0; k-- {
			bits = append(bits, byte(v>>k&1)) //nolint:gosec // a bit
		}
	}
	size := z.side()
	m := newMatrix(size, size)
	for i := range m.Func {
		m.Func[i] = true
	}
	base := 14 + 4*z.layers
	if z.compact {
		base = 11 + 4*z.layers
	}
	align := make([]int, base)
	if z.compact {
		for i := range align {
			align[i] = i
		}
	} else {
		oc, c := base/2, size/2
		for i := range oc {
			off := i + i/15
			align[oc-i-1] = c - off - 1
			align[oc+i] = c + off + 1
		}
	}
	data := func(bit, col, row int) {
		idx := row*size + col
		m.Func[idx] = false
		m.Dark[idx] = bits[bit] == 1
		if bit >= pad {
			m.Owner[idx] = int32((bit - pad) / ws) //nolint:gosec // at most 1664 words
		}
	}
	offset := 0
	for i := range z.layers {
		rowSize := (z.layers-i)*4 + 9
		if !z.compact {
			rowSize += 3
		}
		for j := range rowSize {
			co := j * 2
			for k := range 2 {
				data(offset+co+k, align[i*2+k], align[i*2+j])
				data(offset+rowSize*2+co+k, align[i*2+j], align[base-1-i*2-k])
				data(offset+rowSize*4+co+k, align[base-1-i*2-k], align[base-1-i*2-j])
				data(offset+rowSize*6+co+k, align[base-1-i*2-j], align[i*2+k])
			}
		}
		offset += rowSize * 8
	}
	dark := func(x, y int) { m.Dark[y*size+x] = true }
	c := size / 2
	mode := &bitWriter{}
	var mw []int
	if z.compact {
		mode.put(z.layers-1, 2)
		mode.put(len(words)-1, 6)
		mw = append(mw, mode.bits4()...)
		mw = append(mw, gf16.rsEncode(mw, 5, 1)...)
	} else {
		mode.put(z.layers-1, 5)
		mode.put(len(words)-1, 11)
		mw = append(mw, mode.bits4()...)
		mw = append(mw, gf16.rsEncode(mw, 6, 1)...)
	}
	var mb []byte
	for _, v := range mw {
		for k := 3; k >= 0; k-- {
			mb = append(mb, byte(v>>k&1)) //nolint:gosec // a bit
		}
	}
	if z.compact {
		for i := range 7 {
			o := c - 3 + i
			if mb[i] == 1 {
				dark(o, c-5)
			}
			if mb[i+7] == 1 {
				dark(c+5, o)
			}
			if mb[20-i] == 1 {
				dark(o, c+5)
			}
			if mb[27-i] == 1 {
				dark(c-5, o)
			}
		}
	} else {
		for i := range 10 {
			o := c - 5 + i + i/5
			if mb[i] == 1 {
				dark(o, c-7)
			}
			if mb[i+10] == 1 {
				dark(c+7, o)
			}
			if mb[29-i] == 1 {
				dark(o, c+7)
			}
			if mb[39-i] == 1 {
				dark(c-7, o)
			}
		}
	}
	eye := 5
	if !z.compact {
		eye = 7
	}
	for i := 0; i < eye; i += 2 {
		for j := c - i; j <= c+i; j++ {
			dark(j, c-i)
			dark(j, c+i)
			dark(c-i, j)
			dark(c+i, j)
		}
	}
	dark(c-eye, c-eye)
	dark(c-eye+1, c-eye)
	dark(c-eye, c-eye+1)
	dark(c+eye, c-eye)
	dark(c+eye, c-eye+1)
	dark(c+eye, c+eye-1)
	if !z.compact {
		for i, j := 0, 0; i < base/2-1; i, j = i+15, j+16 {
			for k := c & 1; k < size; k += 2 {
				dark(c-j, k)
				dark(c+j, k)
				dark(k, c-j)
				dark(k, c+j)
			}
		}
	}
	m.Quiet = 0
	m.Size = strconv.Itoa(z.layers)
	if z.compact {
		m.Size = "c" + m.Size
	}
	m.ECC = strconv.Itoa(100 * (total - len(words)) / total)
	m.ECI = eci
	m.BlockOf = make([]int, total)
	m.Budget = []int{(total - len(words)) / 2}
	return m
}
