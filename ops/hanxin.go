package ops

import (
	"strconv"

	"github.com/ZhijieGears/barcode/gen"
)

// hxUnit is a character of the data: a byte, or with GB 18030 data a two-byte or four-byte character.
type hxUnit struct {
	v, bytes int
}

func hxUnits(p payload) []hxUnit {
	d := p.data
	var out []hxUnit
	for i := 0; i < len(d); {
		switch {
		case p.gb && d[i] >= 0x81 && d[i] <= 0xfe && i+3 < len(d) && d[i+1] >= 0x30 && d[i+1] <= 0x39 &&
			d[i+2] >= 0x81 && d[i+2] <= 0xfe && d[i+3] >= 0x30 && d[i+3] <= 0x39:
			out = append(out, hxUnit{d[i]<<24 | d[i+1]<<16 | d[i+2]<<8 | d[i+3], 4})
			i += 4
		case p.gb && d[i] >= 0x81 && d[i] <= 0xfe && i+1 < len(d) && d[i+1] >= 0x40 && d[i+1] <= 0xfe && d[i+1] != 0x7f:
			out = append(out, hxUnit{d[i]<<8 | d[i+1], 2})
			i += 2
		default:
			out = append(out, hxUnit{d[i], 1})
			i++
		}
	}
	return out
}

func hxText1(c int) int {
	switch {
	case c >= '0' && c <= '9':
		return c - '0'
	case c >= 'A' && c <= 'Z':
		return c - 'A' + 10
	case c >= 'a' && c <= 'z':
		return c - 'a' + 36
	}
	return -1
}

// hxText2 is the value of a character in text sub-mode 2, ISO/IEC 20830:2021 table 4.
func hxText2(c int) int {
	switch {
	case c >= 0 && c <= 27:
		return c
	case c >= ' ' && c <= '/':
		return c - ' ' + 28
	case c >= ':' && c <= '@':
		return c - ':' + 44
	case c >= '[' && c <= '`':
		return c - '[' + 51
	case c >= '{' && c <= 127:
		return c - '{' + 57
	}
	return -1
}

func hxRegion1(v int) bool {
	hi, lo := v>>8, v&0xff
	return lo >= 0xa1 && lo <= 0xfe && (hi >= 0xb0 && hi <= 0xd7 || hi >= 0xa1 && hi <= 0xa3) || v >= 0xa8a1 && v <= 0xa8c0
}

func hxRegion2(v int) bool {
	hi, lo := v>>8, v&0xff
	return hi >= 0xd8 && hi <= 0xf7 && lo >= 0xa1 && lo <= 0xfe
}

const (
	hxStart = iota
	hxN0
	hxN1
	hxN2
	hxT1
	hxT2
	hxB
	hxR1
	hxR2
	hxD
	hxF
	hxStates
)

// hxGroup is the encoding mode of a state; the numeric and text states share theirs.
func hxGroup(s int) int {
	switch s {
	case hxN1, hxN2:
		return hxN0
	case hxT2:
		return hxT1
	}
	return s
}

// Mode terminator and indicator lengths in bits, ISO/IEC 20830:2021 table 2: binary has a 13-bit count and no
// terminator, four-byte has an indicator before each character.
var (
	hxTerm  = [hxStates]int{hxN0: 10, hxN1: 10, hxN2: 10, hxT1: 6, hxT2: 6, hxR1: 12, hxR2: 12, hxD: 15}
	hxEntry = [hxStates]int{hxN0: 4, hxT1: 4, hxB: 17, hxR1: 4, hxR2: 4, hxD: 4}
)

type hxStep struct{ prev int }

// hxModes chooses the mode of each character for the fewest bits by dynamic programming over the position and the
// state, which includes the digits in the open numeric group and the text sub-mode.
func hxModes(u []hxUnit) []int {
	const inf = 1 << 40
	n := len(u)
	cost := make([]int, (n+1)*hxStates)
	from := make([]int, (n+1)*hxStates)
	for i := range cost {
		cost[i] = inf
	}
	cost[0] = 0
	for i := range n {
		c := u[i]
		for x := range hxStates {
			cx := cost[i*hxStates+x]
			if cx >= inf {
				continue
			}
			move := func(y, unit int) {
				total := cx + unit
				switch {
				case hxGroup(x) == hxGroup(y):
				case (x == hxR1 && y == hxR2) || (x == hxR2 && y == hxR1):
					total += 12
				default:
					total += hxTerm[x] + hxEntry[hxGroup(y)]
				}
				if total < cost[(i+1)*hxStates+y] {
					cost[(i+1)*hxStates+y] = total
					from[(i+1)*hxStates+y] = x
				}
			}
			if c.bytes == 1 && c.v >= '0' && c.v <= '9' {
				switch x {
				case hxN0:
					move(hxN1, 10)
				case hxN1:
					move(hxN2, 0)
				case hxN2:
					move(hxN0, 0)
				default:
					move(hxN1, 10)
				}
			}
			if c.bytes == 1 {
				sub := hxT1
				if hxText1(c.v) < 0 {
					sub = hxT2
				}
				if hxText2(c.v) >= 0 || sub == hxT1 {
					switch {
					case hxGroup(x) == hxT1 && x != sub, hxGroup(x) != hxT1 && sub == hxT2:
						move(sub, 12)
					default:
						move(sub, 6)
					}
				}
			}
			move(hxB, 8*c.bytes)
			switch c.bytes {
			case 2:
				move(hxD, 15)
				if hxRegion1(c.v) {
					move(hxR1, 12)
				}
				if hxRegion2(c.v) {
					move(hxR2, 12)
				}
			case 4:
				move(hxF, 25)
			}
		}
	}
	end := hxStart
	for s := range hxStates {
		if cost[n*hxStates+s] < inf && cost[n*hxStates+s]+hxTerm[s] < cost[n*hxStates+end]+hxTerm[end] {
			end = s
		}
	}
	modes := make([]int, n)
	for i, s := n, end; i > 0; i-- {
		modes[i-1] = hxGroup(s)
		s = from[i*hxStates+s]
	}
	return modes
}

func hxBits(p payload) *bitWriter {
	w := &bitWriter{}
	if p.eci >= 0 {
		w.put(8, 4)
		switch {
		case p.eci <= 127:
			w.put(p.eci, 8)
		case p.eci <= 16383:
			w.put(2, 2)
			w.put(p.eci, 14)
		default:
			w.put(6, 3)
			w.put(p.eci, 21)
		}
	}
	u := hxUnits(p)
	modes := hxModes(u)
	for pos := 0; pos < len(u); {
		mode := modes[pos]
		end := pos
		for end < len(u) && modes[end] == mode {
			end++
		}
		seg := u[pos:end]
		next := -1
		if end < len(u) {
			next = modes[end]
		}
		prev := -1
		if pos > 0 {
			prev = modes[pos-1]
		}
		switch mode {
		case hxN0:
			w.put(1, 4)
			k := 0
			for i := 0; i < len(seg); i += 3 {
				v := 0
				for k = 0; k < 3 && i+k < len(seg); k++ {
					v = v*10 + seg[i+k].v - '0'
				}
				w.put(v, 10)
			}
			w.put(1020+k, 10)
		case hxT1:
			w.put(2, 4)
			sub := 1
			for _, c := range seg {
				want := 1
				if hxText1(c.v) < 0 {
					want = 2
				}
				if want != sub {
					w.put(62, 6)
					sub = want
				}
				if sub == 1 {
					w.put(hxText1(c.v), 6)
				} else {
					w.put(hxText2(c.v), 6)
				}
			}
			w.put(63, 6)
		case hxB:
			w.put(3, 4)
			count := 0
			for _, c := range seg {
				count += c.bytes
			}
			w.put(count, 13)
			for _, c := range seg {
				w.put(c.v, 8*c.bytes)
			}
		case hxR1, hxR2:
			other := hxR2
			if mode == hxR2 {
				other = hxR1
			}
			if prev != other {
				w.put(map[int]int{hxR1: 4, hxR2: 5}[mode], 4)
			}
			for _, c := range seg {
				hi, lo := c.v>>8, c.v&0xff
				var g int
				switch {
				case mode == hxR2:
					g = 0x5e*(hi-0xd8) + lo - 0xa1
				case c.v >= 0xa8a1 && c.v <= 0xa8c0:
					g = lo - 0xa1 + 0xfca
				case hi >= 0xa1 && hi <= 0xa3:
					g = 0x5e*(hi-0xa1) + lo - 0xa1 + 0xeb0
				default:
					g = 0x5e*(hi-0xb0) + lo - 0xa1
				}
				w.put(g, 12)
			}
			if next == other {
				w.put(4094, 12)
			} else {
				w.put(4095, 12)
			}
		case hxD:
			w.put(6, 4)
			for _, c := range seg {
				hi, lo := c.v>>8, c.v&0xff
				if lo <= 0x7e {
					w.put(0xbe*(hi-0x81)+lo-0x40, 15)
				} else {
					w.put(0xbe*(hi-0x81)+lo-0x41, 15)
				}
			}
			w.put(32767, 15)
		case hxF:
			for _, c := range seg {
				b1, b2, b3, b4 := c.v>>24, c.v>>16&0xff, c.v>>8&0xff, c.v&0xff
				w.put(7, 4)
				w.put(0x3138*(b1-0x81)+0x4ec*(b2-0x30)+0xa*(b3-0x81)+b4-0x30, 21)
			}
		}
		pos = end
	}
	return w
}

func encodeHanXin(p payload, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	level := 2
	if o.ECC != "" {
		level = int(o.ECC[1] - '0')
	}
	w := hxBits(p)
	words := (w.len() + 7) / 8
	version := 0
	if o.Size != "" {
		version, _ = strconv.Atoi(o.Size)
		if hxDataCodewords[level-1][version-1] < words {
			return nil, ProblemCapacity
		}
	} else {
		for v := 1; v <= 84 && version == 0; v++ {
			if hxDataCodewords[level-1][v-1] >= words {
				version = v
			}
		}
		if version == 0 {
			return nil, ProblemCapacity
		}
	}
	data := w.bytes()
	for len(data) < hxDataCodewords[level-1][version-1] {
		data = append(data, 0)
	}
	full, blockOf, budget := hxBlockStream(data, version, level)
	size := 21 + 2*version
	m := hxGrid(size, version)
	// The block stream is read in 13 passes, pass s taking codewords s, s+13, s+26 and so on, ISO/IEC 20830:2021
	// section 5.8.2.
	total := hxTotalCodewords[version-1]
	fence := make([]int, 0, total)
	for s := range 13 {
		for k := s; k < total; k += 13 {
			fence = append(fence, k)
		}
	}
	j := 0
	for i := range m.Dark {
		if m.Func[i] || j >= total*8 {
			continue
		}
		src := fence[j/8]
		m.Dark[i] = full[src]>>(7-j%8)&1 == 1
		m.Owner[i] = int32(src) //nolint:gosec // at most 3886 codewords
		j++
	}
	mask := o.Mask
	if mask < 0 {
		best := -1
		for k := range 4 {
			hxMask(m, k)
			hxFunctionInfo(m, version, level, k)
			if pen := hxPenalty(m); best < 0 || pen < best {
				best, mask = pen, k
			}
			hxMask(m, k)
		}
	}
	hxMask(m, mask)
	hxFunctionInfo(m, version, level, mask)
	m.Quiet = 3
	m.Size, m.ECC, m.Mask, m.ECI = strconv.Itoa(version), "L"+strconv.Itoa(level), mask, p.eci
	m.BlockOf, m.Budget = blockOf, budget
	return m, ""
}

func hxBlockStream(data []int, version, level int) (full, blockOf, budget []int) {
	t := hxBlocks[version-1][level-1]
	pos := 0
	for g := range 3 {
		count, k, ec := t[3*g], t[3*g+1], t[3*g+2]
		for range count {
			d := data[pos : pos+k]
			pos += k
			b := len(budget)
			full = append(full, d...)
			full = append(full, gfHanXin.rsEncode(d, ec, 1)...)
			for range k + ec {
				blockOf = append(blockOf, b)
			}
			budget = append(budget, ec/2)
		}
	}
	return full, blockOf, budget
}

// hxGrid places the finder patterns with their separators, reserves the function information and adds the
// alignment and assistant alignment patterns of versions 4 and up, ISO/IEC 20830:2021 section 5.6 and annex A.
func hxGrid(size, version int) *Matrix {
	m := newMatrix(size, size)
	finder := func(x0, y0 int, rows [7]int) {
		for y := range 7 {
			for x := range 7 {
				m.set(y0+y, x0+x, rows[y]&(0x40>>x) != 0)
			}
		}
	}
	finder(0, 0, [7]int{0x7f, 0x40, 0x5f, 0x50, 0x57, 0x57, 0x57})
	finder(0, size-7, [7]int{0x7f, 0x01, 0x7d, 0x05, 0x75, 0x75, 0x75})
	finder(size-7, 0, [7]int{0x7f, 0x01, 0x7d, 0x05, 0x75, 0x75, 0x75})
	finder(size-7, size-7, [7]int{0x75, 0x75, 0x75, 0x05, 0x7d, 0x01, 0x7f})
	light := func(y, x int) { m.set(y, x, false) }
	for i := range 8 {
		light(7, i)
		light(i, 7)
		light(7, size-i-1)
		light(size-i-1, 7)
		light(i, size-8)
		light(size-8, i)
		light(size-8, size-i-1)
		light(size-i-1, size-8)
	}
	for i := range 9 {
		light(8, i)
		light(i, 8)
		light(8, size-i-1)
		light(size-i-1, 8)
		light(i, size-9)
		light(size-9, i)
		light(size-9, size-i-1)
		light(size-i-1, size-9)
	}
	if version < 4 {
		return m
	}
	plot := func(x, y int, dark bool) {
		if x >= 0 && x < size && y >= 0 && y < size && !m.Func[y*size+x] {
			m.set(y, x, dark)
		}
	}
	assistant := func(x, y int) {
		for dy := -1; dy <= 1; dy++ {
			for dx := -1; dx <= 1; dx++ {
				plot(x+dx, y+dy, dx == 0 && dy == 0)
			}
		}
	}
	k, r, mm := hxModuleK[version-1], hxModuleR[version-1], hxModuleM[version-1]
	step := func(i int) int {
		if i < mm {
			return k
		}
		return r - 1
	}
	for y, i := 0, 0; y < size; y, i = y+step(i), i+1 {
		if i%2 == 0 {
			if mm%2 == 1 {
				assistant(0, y)
			}
		} else {
			if mm%2 == 0 {
				assistant(0, y)
			}
			assistant(size-1, y)
		}
	}
	for x, i := size-1, 0; x >= 0; x, i = x-step(i), i+1 {
		if i%2 == 0 {
			if mm%2 == 1 {
				assistant(x, size-1)
			}
		} else {
			if mm%2 == 0 {
				assistant(x, size-1)
			}
			assistant(x, 0)
		}
	}
	column := true
	for y, i := 0, 0; y < size; y, i = y+step(i), i+1 {
		h := step(i)
		row := column
		column = !column
		for x, j := size-1, 0; x >= 0; x, j = x-step(j), j+1 {
			w := step(j)
			if row && !(y == 0 && x == size-1) {
				plot(x, y, true)
				plot(x-1, y+1, false)
				for d := 1; d <= w; d++ {
					plot(x-d, y, true)
					plot(x-d-1, y+1, false)
				}
				for d := 1; d < h; d++ {
					plot(x, y+d, true)
					plot(x-1, y+d+1, false)
				}
			}
			row = !row
		}
	}
	return m
}

// hxMask flips the data modules of mask 1 to 3 (mask 0 is none), ISO/IEC 20830:2021 table 8, with i and j the
// row and column counted from 1.
func hxMask(m *Matrix, mask int) {
	if mask == 0 {
		return
	}
	for y := range m.Rows {
		for x := range m.Cols {
			k := y*m.Cols + x
			if m.Func[k] {
				continue
			}
			i, j := y+1, x+1
			var flip bool
			switch mask {
			case 1:
				flip = (i+j)%2 == 0
			case 2:
				flip = ((i+j)%3+j%3)%2 == 0
			default:
				flip = (i%j+j%i+i%3+j%3)%2 == 0
			}
			if flip {
				m.Dark[k] = !m.Dark[k]
			}
		}
	}
}

// hxFunctionInfo writes the version, level and mask with their check words over GF(16) into the four function
// information regions, ISO/IEC 20830:2021 section 5.7.
func hxFunctionInfo(m *Matrix, version, level, mask int) {
	w := &bitWriter{}
	w.put(version+20, 8)
	w.put(level-1, 2)
	w.put(mask, 2)
	words := w.bits4()
	for _, e := range gf16.rsEncode(words, 4, 1) {
		w.put(e, 4)
	}
	w.put(0, 6)
	b := w.bits
	n := m.Rows
	put := func(y, x int, bit byte) { m.Dark[y*n+x] = bit == 1 }
	for i := range 9 {
		put(8, i, b[i])
		put(n-9, n-i-1, b[i])
		put(8-i, 8, b[i+8])
		put(n-9+i, n-9, b[i+8])
		put(i, n-9, b[i+17])
		put(n-1-i, 8, b[i+17])
		put(8, n-9+i, b[i+25])
		put(n-9, 8-i, b[i+25])
	}
}

// hxPenalty scores a masked symbol, ISO/IEC 20830:2021 section 5.8.4.3: 50 for each 1:1:1:1:3 or 3:1:1:1:1 pattern
// with three light modules (or the edge) before or after it, and 4 per module of each run of three or more modules
// of one colour, in rows and columns.
func hxPenalty(m *Matrix) int {
	n := m.Rows
	score := 0
	for pass := range 2 {
		at := func(a, b int) bool { return m.Dark[a*n+b] }
		if pass == 1 {
			at = func(a, b int) bool { return m.Dark[b*n+a] }
		}
		for a := range n {
			for b := 0; b <= n-7; b++ {
				if !(at(a, b) && at(a, b+1) != at(a, b+5) && at(a, b+2) && !at(a, b+3) && at(a, b+4) && at(a, b+6)) {
					continue
				}
				clear := func(from, step int) bool {
					for k := range 3 {
						p := from + step*k
						if p < 0 || p >= n {
							return true
						}
						if at(a, p) {
							return false
						}
					}
					return true
				}
				if clear(b-1, -1) || clear(b+7, 1) {
					score += 50
				}
				b++
			}
			run := 0
			state := false
			for b := range n {
				if at(a, b) == state {
					run++
					continue
				}
				if run >= 3 {
					score += 4 * run
				}
				run, state = 1, at(a, b)
			}
			if run >= 3 {
				score += 4 * run
			}
		}
	}
	return score
}
