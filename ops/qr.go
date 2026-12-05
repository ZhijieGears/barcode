package ops

import (
	"strconv"

	"github.com/ZhijieGears/barcode/gen"
)

// Data codewords by error correction level (L, M, Q, H) and version, ISO/IEC 18004:2015 table 7.
var qrDataCodewords = [4][40]int{
	{
		19, 34, 55, 80, 108, 136, 156, 194, 232, 274, 324, 370, 428, 461, 523, 589, 647, 721, 795, 861, 932, 1006,
		1094, 1174, 1276, 1370, 1468, 1531, 1631, 1735, 1843, 1955, 2071, 2191, 2306, 2434, 2566, 2702, 2812, 2956,
	},
	{
		16, 28, 44, 64, 86, 108, 124, 154, 182, 216, 254, 290, 334, 365, 415, 453, 507, 563, 627, 669, 714, 782, 860,
		914, 1000, 1062, 1128, 1193, 1267, 1373, 1455, 1541, 1631, 1725, 1812, 1914, 1992, 2102, 2216, 2334,
	},
	{
		13, 22, 34, 48, 62, 76, 88, 110, 132, 154, 180, 206, 244, 261, 295, 325, 367, 397, 445, 485, 512, 568, 614,
		664, 718, 754, 808, 871, 911, 985, 1033, 1115, 1171, 1231, 1286, 1354, 1426, 1502, 1582, 1666,
	},
	{
		9, 16, 26, 36, 46, 60, 66, 86, 100, 122, 140, 158, 180, 197, 223, 253, 283, 313, 341, 385, 406, 442, 464, 514,
		538, 596, 628, 661, 701, 745, 793, 845, 901, 961, 986, 1054, 1096, 1142, 1222, 1276,
	},
}

// Codewords of each version, ISO/IEC 18004:2015 table 1.
var qrTotalCodewords = [40]int{
	26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991, 1085, 1156, 1258,
	1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876, 3034, 3196, 3362, 3532, 3706,
}

// Error correction blocks by level and version, ISO/IEC 18004:2015 table 9.
var qrBlocks = [4][40]int{
	{
		1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19,
		19, 20, 21, 22, 24, 25,
	},
	{
		1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31,
		33, 35, 37, 38, 40, 43, 45, 47, 49,
	},
	{
		1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40,
		43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
	},
	{
		1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48,
		51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
	},
}

// Row and column of the centres of the alignment patterns, ISO/IEC 18004:2015 table E.1.
var qrAlignment = [40][]int{
	{},
	{6, 18},
	{6, 22},
	{6, 26},
	{6, 30},
	{6, 34},
	{6, 22, 38},
	{6, 24, 42},
	{6, 26, 46},
	{6, 28, 50},
	{6, 30, 54},
	{6, 32, 58},
	{6, 34, 62},
	{6, 26, 46, 66},
	{6, 26, 48, 70},
	{6, 26, 50, 74},
	{6, 30, 54, 78},
	{6, 30, 56, 82},
	{6, 30, 58, 86},
	{6, 34, 62, 90},
	{6, 28, 50, 72, 94},
	{6, 26, 50, 74, 98},
	{6, 30, 54, 78, 102},
	{6, 28, 54, 80, 106},
	{6, 32, 58, 84, 110},
	{6, 30, 58, 86, 114},
	{6, 34, 62, 90, 118},
	{6, 26, 50, 74, 98, 122},
	{6, 30, 54, 78, 102, 126},
	{6, 26, 52, 78, 104, 130},
	{6, 30, 56, 82, 108, 134},
	{6, 34, 60, 86, 112, 138},
	{6, 30, 58, 86, 114, 142},
	{6, 34, 62, 90, 118, 146},
	{6, 30, 54, 78, 102, 126, 150},
	{6, 24, 50, 76, 102, 128, 154},
	{6, 28, 54, 80, 106, 132, 158},
	{6, 32, 58, 84, 110, 136, 162},
	{6, 26, 54, 82, 110, 138, 166},
	{6, 30, 58, 86, 114, 142, 170},
}

const qrAlnum = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"

const (
	qrNumeric = iota
	qrAlnumMode
	qrByte
	qrKanji
)

// Character count bits by mode for versions 1-9, 10-26, 27-40, ISO/IEC 18004:2015 table 3.
var qrCountBits = [4][3]int{{10, 12, 14}, {9, 11, 13}, {8, 16, 16}, {8, 10, 12}}

var qrModeIndicator = [4]int{1, 2, 4, 8}

func qrLevel(s string) int {
	switch s {
	case "L":
		return 0
	case "Q":
		return 2
	case "H":
		return 3
	}
	return 1
}

type segment struct {
	mode     int
	from, to int
}

func isSJISKanji(a, b int) bool {
	c := a<<8 | b
	return (c >= 0x8140 && c <= 0x9ffc || c >= 0xe040 && c <= 0xebbf) && b >= 0x40 && b != 0x7f
}

func qrAlnumOf(c int, gs1 bool) int {
	if c == FNC1 {
		return 1
	}
	if c >= 0 && c < 128 && c != '%' {
		for i := 0; i < len(qrAlnum); i++ {
			if int(qrAlnum[i]) == c {
				return 1
			}
		}
		return 0
	}
	if c == '%' {
		if gs1 {
			return 2
		}
		return 1
	}
	return 0
}

func qrSegments(p payload, class int) []segment {
	const inf = 1 << 40
	n := len(p.data)
	cost := make([][4]int, n+1)
	type back struct {
		prev  int
		fresh bool
		k     int
	}
	from := make([][4]back, n+1)
	for i := range cost {
		cost[i] = [4]int{inf, inf, inf, inf}
	}
	for i := range n {
		best, bestMode := inf, -1
		for m := range 4 {
			if cost[i][m] < best {
				best, bestMode = cost[i][m], m
			}
		}
		if i == 0 {
			best = 0
		}
		c := p.data[i]
		for m := range 4 {
			k, unit := 1, 0
			switch m {
			case qrNumeric:
				if c < '0' || c > '9' {
					continue
				}
				unit = 20
			case qrAlnumMode:
				a := qrAlnumOf(c, p.gs1)
				if a == 0 {
					continue
				}
				unit = 33 * a
			case qrByte:
				unit = 48
			case qrKanji:
				if !p.sjis || i+1 >= n || c < 0 || p.data[i+1] < 0 || !isSJISKanji(c, p.data[i+1]) {
					continue
				}
				k, unit = 2, 78
			}
			header := (4 + qrCountBits[m][class]) * 6
			if cost[i][m] < inf && cost[i][m]+unit < cost[i+k][m] {
				cost[i+k][m] = cost[i][m] + unit
				from[i+k][m] = back{prev: m, k: k}
			}
			if best+header+unit < cost[i+k][m] {
				cost[i+k][m] = best + header + unit
				from[i+k][m] = back{prev: bestMode, fresh: true, k: k}
			}
		}
	}
	end := 0
	for m := range 4 {
		if cost[n][m] < cost[n][end] {
			end = m
		}
	}
	var segs []segment
	i, m := n, end
	to := n
	for i > 0 {
		b := from[i][m]
		i -= b.k
		if b.fresh {
			segs = append(segs, segment{mode: m, from: i, to: to})
			to = i
			m = b.prev
		}
	}
	for l, r := 0, len(segs)-1; l < r; l, r = l+1, r-1 {
		segs[l], segs[r] = segs[r], segs[l]
	}
	return segs
}

func qrWriteSegment(w *bitWriter, p payload, s segment, class int) {
	d := p.data[s.from:s.to]
	maxCount := 1<<qrCountBits[s.mode][class] - 1
	switch s.mode {
	case qrNumeric:
		for len(d) > 0 {
			chunk := d[:min(len(d), maxCount)]
			w.put(qrModeIndicator[qrNumeric], 4)
			w.put(len(chunk), qrCountBits[qrNumeric][class])
			for i := 0; i < len(chunk); i += 3 {
				v, k := 0, 0
				for ; k < 3 && i+k < len(chunk); k++ {
					v = v*10 + chunk[i+k] - '0'
				}
				w.put(v, []int{0, 4, 7, 10}[k])
			}
			d = d[len(chunk):]
		}
	case qrAlnumMode:
		var vals []int
		for _, c := range d {
			switch {
			case c == FNC1:
				vals = append(vals, 38)
			case c == '%' && p.gs1:
				vals = append(vals, 38, 38)
			default:
				for i := 0; i < len(qrAlnum); i++ {
					if int(qrAlnum[i]) == c {
						vals = append(vals, i)
					}
				}
			}
		}
		for len(vals) > 0 {
			chunk := vals[:min(len(vals), maxCount)]
			if len(chunk) < len(vals) && len(chunk)%2 == 1 {
				chunk = chunk[:len(chunk)-1]
			}
			w.put(qrModeIndicator[qrAlnumMode], 4)
			w.put(len(chunk), qrCountBits[qrAlnumMode][class])
			for i := 0; i+1 < len(chunk); i += 2 {
				w.put(chunk[i]*45+chunk[i+1], 11)
			}
			if len(chunk)%2 == 1 {
				w.put(chunk[len(chunk)-1], 6)
			}
			vals = vals[len(chunk):]
		}
	case qrByte:
		for len(d) > 0 {
			chunk := d[:min(len(d), maxCount)]
			w.put(qrModeIndicator[qrByte], 4)
			w.put(len(chunk), qrCountBits[qrByte][class])
			for _, c := range chunk {
				if c == FNC1 {
					c = 0x1d
				}
				w.put(c, 8)
			}
			d = d[len(chunk):]
		}
	case qrKanji:
		for len(d) > 0 {
			chunk := d[:min(len(d), 2*maxCount)]
			w.put(qrModeIndicator[qrKanji], 4)
			w.put(len(chunk)/2, qrCountBits[qrKanji][class])
			for i := 0; i < len(chunk); i += 2 {
				c := chunk[i]<<8 | chunk[i+1]
				if c <= 0x9ffc {
					c -= 0x8140
				} else {
					c -= 0xc140
				}
				w.put((c>>8)*0xc0+c&0xff, 13)
			}
			d = d[len(chunk):]
		}
	}
}

func writeECI(w *bitWriter, eci int) {
	switch {
	case eci < 128:
		w.put(eci, 8)
	case eci < 16384:
		w.put(0x8000|eci, 16)
	default:
		w.put(0xc00000|eci, 24)
	}
}

func qrClass(version int) int {
	switch {
	case version <= 9:
		return 0
	case version <= 26:
		return 1
	}
	return 2
}

func qrBits(p payload, version int) *bitWriter {
	class := qrClass(version)
	w := &bitWriter{}
	if p.eci >= 0 {
		w.put(7, 4)
		writeECI(w, p.eci)
	}
	if p.gs1 {
		w.put(5, 4)
	}
	data := p
	if p.gs1 {
		data.data = p.data[1:]
	}
	for _, s := range qrSegments(data, class) {
		qrWriteSegment(w, data, s, class)
	}
	return w
}

func encodeQR(p payload, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	level := qrLevel(o.ECC)
	versions := []int{}
	if o.Size != "" {
		v, _ := strconv.Atoi(o.Size)
		versions = append(versions, v)
	} else {
		for v := 1; v <= 40; v++ {
			versions = append(versions, v)
		}
	}
	var w *bitWriter
	version := 0
	for _, v := range versions {
		if w == nil || qrClass(v) != qrClass(version) {
			w = qrBits(p, v)
		}
		version = v
		if w.len() <= qrDataCodewords[level][v-1]*8 {
			break
		}
		version = -1
	}
	if version < 0 {
		return nil, ProblemCapacity
	}
	capacity := qrDataCodewords[level][version-1] * 8
	w.put(0, min(4, capacity-w.len()))
	if r := w.len() % 8; r != 0 {
		w.put(0, 8-r)
	}
	data := w.bytes()
	for i := 0; len(data) < capacity/8; i++ {
		data = append(data, []int{0xec, 0x11}[i%2])
	}
	codewords, blockOf, budget := qrInterleave(data, version, level)
	m := qrMatrix(version)
	qrPlace(m, codewords)
	mask := o.Mask
	if mask < 0 {
		n := m.Rows
		base, data, b := maskBoards(m)
		best := -1
		for k := range 8 {
			b.masked(base, qrMasks.get()[k], data)
			qrFormatCells(n, level, k, b.set)
			if pen := penalty(b); best < 0 || pen < best {
				best, mask = pen, k
			}
		}
	}
	qrApplyMask(m, mask)
	qrFormat(m, level, mask)
	m.Quiet = 4
	m.Size, m.ECC, m.Mask, m.ECI = strconv.Itoa(version), "LMQH"[level:level+1], mask, p.eci
	m.BlockOf, m.Budget = blockOf, budget
	return m, ""
}

// Misdecode protection codewords of the small symbols, ISO/IEC 18004:2015 table 9 note: version 1 L 3, M 2, Q and
// H 1; version 2 L 2; version 3 L 1.
func qrMisdecode(version, level int) int {
	switch {
	case version == 1:
		return [4]int{3, 2, 1, 1}[level]
	case version == 2 && level == 0:
		return 2
	case version == 3 && level == 0:
		return 1
	}
	return 0
}

func interleave(data []int, total, blocks int, g *galois, first int) (out, blockOf, capacity []int) {
	ec := (total - len(data)) / blocks
	short := len(data) / blocks
	long := len(data) % blocks
	var bd, be [][]int
	pos := 0
	for b := range blocks {
		n := short
		if b >= blocks-long {
			n++
		}
		d := data[pos : pos+n]
		pos += n
		bd = append(bd, d)
		be = append(be, g.rsEncode(d, ec, first))
		capacity = append(capacity, ec/2)
	}
	for i := range short + 1 {
		for b := range blocks {
			if i < len(bd[b]) {
				out = append(out, bd[b][i])
				blockOf = append(blockOf, b)
			}
		}
	}
	for i := range ec {
		for b := range blocks {
			out = append(out, be[b][i])
			blockOf = append(blockOf, b)
		}
	}
	return out, blockOf, capacity
}

func qrInterleave(data []int, version, level int) ([]int, []int, []int) {
	out, blockOf, capacity := interleave(data, qrTotalCodewords[version-1], qrBlocks[level][version-1], gfQR.get(), 0)
	p := qrMisdecode(version, level)
	for i := range capacity {
		capacity[i] = (2*capacity[i] - p) / 2
	}
	return out, blockOf, capacity
}

func qrMatrix(version int) *Matrix {
	n := 17 + 4*version
	m := newMatrix(n, n)
	m.Coverable, m.Owner = make([]bool, n*n), make([]int32, n*n)
	for i := range m.Owner {
		m.Owner[i] = -1
	}
	finder := func(r0, c0 int) {
		for r := -1; r <= 7; r++ {
			for c := -1; c <= 7; c++ {
				if r0+r < 0 || r0+r >= n || c0+c < 0 || c0+c >= n {
					continue
				}
				dark := r >= 0 && r <= 6 && c >= 0 && c <= 6 &&
					(r == 0 || r == 6 || c == 0 || c == 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4))
				m.set(r0+r, c0+c, dark)
			}
		}
	}
	finder(0, 0)
	finder(0, n-7)
	finder(n-7, 0)
	for i := 8; i < n-8; i++ {
		m.set(6, i, i%2 == 0)
		m.set(i, 6, i%2 == 0)
	}
	pos := qrAlignment[version-1]
	for _, r := range pos {
		for _, c := range pos {
			if (r == 6 && c == 6) || (r == 6 && c == pos[len(pos)-1]) || (r == pos[len(pos)-1] && c == 6) {
				continue
			}
			for dr := -2; dr <= 2; dr++ {
				for dc := -2; dc <= 2; dc++ {
					m.set(r+dr, c+dc, max(abs(dr), abs(dc)) != 1)
					m.Coverable[(r+dr)*n+c+dc] = true
				}
			}
		}
	}
	for i := range 9 {
		m.Func[8*n+i] = true
		m.Func[i*n+8] = true
	}
	for i := range 8 {
		m.Func[8*n+n-1-i] = true
		m.Func[(n-1-i)*n+8] = true
	}
	m.set(n-8, 8, true)
	if version >= 7 {
		info := version<<12 | bch(version, 0x1f25, 12)
		k := 0
		for i := range 6 {
			for j := range 3 {
				bit := info>>k&1 == 1
				m.set(i, n-11+j, bit)
				m.set(n-11+j, i, bit)
				k++
			}
		}
	}
	return m
}

func abs(x int) int {
	if x < 0 {
		return -x
	}
	return x
}

func bch(v, poly, bits int) int {
	r := v << bits
	for i := bitLen(r) - 1; i >= bits; i-- {
		if r>>i&1 == 1 {
			r ^= poly << (i - bits)
		}
	}
	return r
}

func bitLen(x int) int {
	n := 0
	for x > 0 {
		n++
		x >>= 1
	}
	return n
}

func qrPlace(m *Matrix, codewords []int) {
	n := m.Rows
	bit := 0
	up := true
	for x := n - 1; x > 0; x -= 2 {
		if x == 6 {
			x--
		}
		for k := range n {
			y := k
			if up {
				y = n - 1 - k
			}
			for i := range 2 {
				c := x - i
				idx := y*n + c
				if m.Func[idx] {
					continue
				}
				if bit/8 < len(codewords) {
					m.Dark[idx] = codewords[bit/8]>>(7-bit%8)&1 == 1
					m.Owner[idx] = int32(bit / 8)
				}
				bit++
			}
		}
		up = !up
	}
}

var qrMasks = lazy[*[8]maskPattern]{build: func() *[8]maskPattern {
	var t [8]maskPattern
	for k := range t {
		t[k] = maskPatternOf(177, 12, func(r, c int) bool { return qrMaskBit(k, r, c) })
	}
	return &t
}}

func qrMaskBit(mask, r, c int) bool {
	switch mask {
	case 0:
		return (r+c)%2 == 0
	case 1:
		return r%2 == 0
	case 2:
		return c%3 == 0
	case 3:
		return (r+c)%3 == 0
	case 4:
		return (r/2+c/3)%2 == 0
	case 5:
		return r*c%2+r*c%3 == 0
	case 6:
		return (r*c%2+r*c%3)%2 == 0
	}
	return ((r+c)%2+r*c%3)%2 == 0
}

func qrApplyMask(m *Matrix, mask int) {
	for r := range m.Rows {
		for c := range m.Cols {
			if i := r*m.Cols + c; !m.Func[i] && qrMaskBit(mask, r, c) {
				m.Dark[i] = !m.Dark[i]
			}
		}
	}
}

func qrFormat(m *Matrix, level, mask int) {
	qrFormatCells(m.Rows, level, mask, func(r, c int, v bool) { m.Dark[r*m.Rows+c] = v })
}

// qrFormatCells gives the format information modules of a symbol n modules across, ISO/IEC 18004:2015 section 7.9.
func qrFormatCells(n, level, mask int, put func(r, c int, dark bool)) {
	info := (([4]int{1, 0, 3, 2}[level]<<3|mask)<<10 | bch([4]int{1, 0, 3, 2}[level]<<3|mask, 0x537, 10)) ^ 0x5412
	coords := [15][2]int{{0, 8}, {1, 8}, {2, 8}, {3, 8}, {4, 8}, {5, 8}, {7, 8}, {8, 8}, {8, 7}, {8, 5}, {8, 4}, {8, 3}, {8, 2}, {8, 1}, {8, 0}}
	for i := range 15 {
		bit := info>>i&1 == 1
		put(coords[i][0], coords[i][1], bit)
		if i < 8 {
			put(8, n-1-i, bit)
		} else {
			put(n-7+i-8, 8, bit)
		}
	}
}

// penalty scores a masked symbol by the rules of ISO/IEC 18004:2015 section 7.8.3.1 (N1 = 3, N2 = 3, N3 = 40,
// N4 = 10).
func penalty(b *board) int {
	n := b.n
	score, dark := 0, 0
	in2 := span(0, n-1)
	for r := range n {
		score += penaltyLine(b.rows[r], n) + penaltyLine(b.cols[r], n)
		dark += b.rows[r].count()
		if r+1 < n {
			x, y := b.rows[r], b.rows[r+1]
			score += 3 * x.xor(y).not().and(x.same()).and(y.same()).and(in2).count()
		}
	}
	score += abs(dark*20-n*n*10) / (n * n) * 10
	return score
}

// penaltyLine scores features 1 and 3 of ISO/IEC 18004:2015 section 7.8.3.1 in a line of n modules: n-2 for each
// run of n >= 5 modules of one colour, 40 for each 1:1:3:1:1 dark-light-dark-light-dark pattern with four light
// modules (or the edge) before or after it.
func penaltyLine(x bitLine, n int) int {
	eq := x.same()
	s5 := eq.and(eq.shr(1)).and(eq.shr(2)).and(eq.shr(3)).and(span(0, n-4))
	score := s5.count() + 2*s5.andNot(s5.shl(1)).count()
	nx := x.not()
	core := x.and(nx.shr(1)).and(x.shr(2)).and(x.shr(3)).and(x.shr(4)).and(nx.shr(5)).and(x.shr(6))
	light := nx.and(nx.shr(1)).and(nx.shr(2)).and(nx.shr(3))
	return score + 40*core.and(light.shl(4).or(light.shr(7))).count()
}
