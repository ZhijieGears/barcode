package ops

import (
	"fmt"
	"math/big"
	"strconv"

	"github.com/ZhijieGears/barcode/gen"
)

const (
	pdfAlpha = iota
	pdfLower
	pdfMixed
	pdfPunct
)

const (
	pdfLatchText    = 900
	pdfLatchByte    = 901
	pdfLatchNumeric = 902
	pdfShiftByte    = 913
	pdfLatchByte6   = 924
)

// Text compaction values, ISO/IEC 15438:2015 table 3: mixed and punctuation sub-modes.
const (
	pdfMixedChars = "0123456789&\r\t,:#-.$/+%*=^"
	pdfPunctChars = ";<>@[\\]_`~!\r\t,:\n-.$/\"|*()?{}'"
)

func pdfValue(sub, c int) int {
	switch sub {
	case pdfAlpha:
		if c >= 'A' && c <= 'Z' {
			return c - 'A'
		}
		if c == ' ' {
			return 26
		}
	case pdfLower:
		if c >= 'a' && c <= 'z' {
			return c - 'a'
		}
		if c == ' ' {
			return 26
		}
	case pdfMixed:
		if c == ' ' {
			return 26
		}
		for i := 0; i < len(pdfMixedChars); i++ {
			if int(pdfMixedChars[i]) == c {
				return i
			}
		}
	case pdfPunct:
		for i := 0; i < len(pdfPunctChars); i++ {
			if int(pdfPunctChars[i]) == c {
				return i
			}
		}
	}
	return -1
}

// Sub-mode latches, ISO/IEC 15438:2015 figure 6: ll 27, ml 28, pl 25, al 28 in mixed and 29 in punctuation.
var pdfLatches = [4][4][]int{
	pdfAlpha: {pdfLower: {27}, pdfMixed: {28}, pdfPunct: {28, 25}},
	pdfLower: {pdfAlpha: {28, 28}, pdfMixed: {28}, pdfPunct: {28, 25}},
	pdfMixed: {pdfAlpha: {28}, pdfLower: {27}, pdfPunct: {25}},
	pdfPunct: {pdfAlpha: {29}, pdfLower: {29, 27}, pdfMixed: {29, 28}},
}

// pdfTextMove writes a character from a sub-mode: its values and the sub-mode after them.
type pdfTextMove struct {
	vals    [3]int
	n, next int
}

// pdfTextMoves gives the ways to write a character from a sub-mode, staying in it first, then shifts, then latches.
func pdfTextMoves(sub, c int) (moves [6]pdfTextMove, count int) {
	add := func(next, v int, pre ...int) {
		mv := pdfTextMove{n: len(pre) + 1, next: next}
		copy(mv.vals[:], pre)
		mv.vals[len(pre)] = v
		moves[count] = mv
		count++
	}
	if v := pdfValue(sub, c); v >= 0 {
		add(sub, v)
		return moves, count
	}
	if v := pdfValue(pdfAlpha, c); v >= 0 && sub == pdfLower {
		add(sub, v, 27)
	}
	if v := pdfValue(pdfPunct, c); v >= 0 && sub != pdfPunct {
		add(sub, v, 29)
	}
	for t := range 4 {
		if v := pdfValue(t, c); v >= 0 && t != sub {
			add(t, v, pdfLatches[sub][t]...)
		}
	}
	return moves, count
}

func pdfNumericWords(digits int) int {
	return digits/44*15 + (digits%44)/3 + min(digits%44, 1)
}

const (
	pdfStateByte    = 8
	pdfStateNumeric = 14
	pdfStates       = 15
)

// Steps of the encodation: latches to byte and text compaction at a position, a run of digits in numeric
// compaction, a byte after shift 913 in text, a byte in byte compaction, and the text moves (pdfStepText+k).
const (
	pdfStepLatchByte = iota
	pdfStepLatchText
	pdfStepNumeric
	pdfStepShift
	pdfStepByte
	pdfStepText
)

type pdfStep struct{ prev, kind uint8 }

// pdfPad is the half codeword that completes the last text codeword.
func pdfPad(s int) int {
	if s < pdfStateByte {
		return s % 2
	}
	return 0
}

// pdfCodewords chooses the compaction modes and text sub-modes of the fewest codewords by dynamic programming in
// half codewords over the position and the state: a text sub-mode with an even or odd number of values written,
// byte compaction with the bytes written modulo 6, or numeric compaction after a run of digits.
func pdfCodewords(data []int) []int {
	const inf = 1 << 30
	n := len(data)
	cost := make([]int32, (n+1)*pdfStates)
	from := make([]pdfStep, (n+1)*pdfStates)
	numFrom := make([]int32, n+1)
	for i := range cost {
		cost[i] = inf
	}
	cost[0] = 0
	relax := func(i, s int, c int32, prev, kind int) {
		if c < cost[i*pdfStates+s] {
			cost[i*pdfStates+s] = c
			from[i*pdfStates+s] = pdfStep{uint8(prev), uint8(kind)} //nolint:gosec // fewer than 256 states and steps
		}
	}
	runEnd := 0
	for i := 0; i <= n; i++ {
		row := cost[i*pdfStates : (i+1)*pdfStates]
		for s := range 8 {
			if row[s] < inf {
				relax(i, pdfStateByte, row[s]+int32(s%2)+2, s, pdfStepLatchByte)
			}
		}
		if row[pdfStateNumeric] < inf {
			relax(i, pdfStateByte, row[pdfStateNumeric]+2, pdfStateNumeric, pdfStepLatchByte)
		}
		for s := pdfStateByte; s <= pdfStateNumeric; s++ {
			if row[s] < inf {
				relax(i, 0, row[s]+2, s, pdfStepLatchText)
			}
		}
		if i == n {
			break
		}
		c := data[i]
		if runEnd <= i {
			for runEnd = i; runEnd < n && data[runEnd] >= '0' && data[runEnd] <= '9'; runEnd++ {
			}
		}
		if runEnd > i {
			for s := range pdfStateNumeric {
				nc := row[s] + int32(pdfPad(s)+2+2*pdfNumericWords(runEnd-i)) //nolint:gosec // at most 8000 digits
				if row[s] < inf && nc < cost[runEnd*pdfStates+pdfStateNumeric] {
					relax(runEnd, pdfStateNumeric, nc, s, pdfStepNumeric)
					numFrom[runEnd] = int32(i) //nolint:gosec // at most 8000 characters
				}
			}
		}
		for s := range 8 {
			if row[s] >= inf {
				continue
			}
			sub, par := s/2, s%2
			moves, count := pdfTextMoves(sub, c)
			for k, mv := range moves[:count] {
				relax(i+1, mv.next*2+(par+mv.n)%2, row[s]+int32(mv.n), s, pdfStepText+k) //nolint:gosec // at most 3
			}
			if c >= 0 && (par == 0 || sub != pdfPunct) {
				relax(i+1, sub*2, row[s]+int32(par)+4, s, pdfStepShift) //nolint:gosec // 0 or 1
			}
		}
		for k := range 6 {
			s := pdfStateByte + k
			if row[s] < inf && c >= 0 {
				step := int32(2)
				if k == 5 {
					step = 0
				}
				relax(i+1, pdfStateByte+(k+1)%6, row[s]+step, s, pdfStepByte)
			}
		}
	}
	end := 0
	for s := 1; s < pdfStates; s++ {
		if cost[n*pdfStates+s]+int32(pdfPad(s)) < cost[n*pdfStates+end]+int32(pdfPad(end)) { //nolint:gosec // 0 or 1
			end = s
		}
	}
	type step struct{ prev, kind, from, to int }
	var steps []step
	for i, s := n, end; i > 0 || s != 0; {
		st := from[i*pdfStates+s]
		j := i
		switch kind := int(st.kind); {
		case kind == pdfStepNumeric:
			j = int(numFrom[i])
		case kind >= pdfStepShift:
			j = i - 1
		}
		steps = append(steps, step{int(st.prev), int(st.kind), j, i})
		i, s = j, int(st.prev)
	}
	var out, text, bytes []int
	flushText := func() {
		if len(text)%2 == 1 {
			text = append(text, 29)
		}
		for k := 0; k < len(text); k += 2 {
			out = append(out, text[k]*30+text[k+1])
		}
		text = text[:0]
	}
	flushBytes := func() {
		if len(bytes) == 0 {
			return
		}
		if len(bytes)%6 == 0 {
			out = append(out, pdfLatchByte6)
		} else {
			out = append(out, pdfLatchByte)
		}
		out = append(out, pdfBytes(bytes)...)
		bytes = bytes[:0]
	}
	for k := len(steps) - 1; k >= 0; k-- {
		st := steps[k]
		switch st.kind {
		case pdfStepNumeric:
			flushText()
			flushBytes()
			out = append(out, pdfLatchNumeric)
			out = append(out, pdfNumeric(data[st.from:st.to])...)
		case pdfStepLatchByte:
			flushText()
		case pdfStepLatchText:
			flushBytes()
			out = append(out, pdfLatchText)
		case pdfStepShift:
			flushText()
			out = append(out, pdfShiftByte, data[st.from])
		case pdfStepByte:
			bytes = append(bytes, data[st.from])
		default:
			moves, _ := pdfTextMoves(st.prev/2, data[st.from])
			mv := moves[st.kind-pdfStepText]
			text = append(text, mv.vals[:mv.n]...)
		}
	}
	flushText()
	flushBytes()
	return out
}

func pdfBytes(b []int) []int {
	var out []int
	for len(b) >= 6 {
		v := 0
		for _, c := range b[:6] {
			v = v<<8 | c
		}
		var g [5]int
		for k := 4; k >= 0; k-- {
			g[k] = v % 900
			v /= 900
		}
		out = append(out, g[:]...)
		b = b[6:]
	}
	return append(out, b...)
}

func pdfNumeric(d []int) []int {
	var out []int
	for len(d) > 0 {
		g := d[:min(len(d), 44)]
		s := make([]byte, 0, len(g)+1)
		s = append(s, '1')
		for _, c := range g {
			s = append(s, byte(c)) //nolint:gosec // a digit
		}
		v, _ := new(big.Int).SetString(string(s), 10)
		var words []int
		q, r, b900 := new(big.Int), new(big.Int), big.NewInt(900)
		for v.Sign() > 0 {
			q.QuoRem(v, b900, r)
			words = append(words, int(r.Int64()))
			v, q = q, v
		}
		for k := len(words) - 1; k >= 0; k-- {
			out = append(out, words[k])
		}
		d = d[len(g):]
	}
	return out
}

// pdfECWords computes the error correction codewords of level 0 to 8 over the prime field of 929 with the
// generator polynomial whose roots are 3^1 to 3^k, and gives their complements, ISO/IEC 15438:2015 section 5.10.
func pdfECWords(data []int, k int) []int {
	g := []int{1}
	root := 1
	for range k {
		root = root * 3 % 929
		next := make([]int, len(g)+1)
		for i, c := range g {
			next[i] = (next[i] + c) % 929
			next[i+1] = (next[i+1] + c*(929-root)) % 929
		}
		g = next
	}
	rem := make([]int, k)
	for _, d := range data {
		f := (d + rem[0]) % 929
		for i := range k - 1 {
			rem[i] = (rem[i+1] + 929*929 - f*g[i+1]) % 929
		}
		rem[k-1] = (929*929 - f*g[k]) % 929
	}
	for i := range rem {
		rem[i] = (929 - rem[i]) % 929
	}
	return rem
}

func pdfECI(eci int) []int {
	switch {
	case eci < 900:
		return []int{927, eci}
	case eci < 810900:
		return []int{926, eci/900 - 1, eci % 900}
	}
	return []int{925, eci - 810900}
}

// pdfLevel is the recommended minimum error correction level by the number of data codewords, ISO/IEC
// 15438:2015 annex E.
func pdfLevel(data int) int {
	switch {
	case data <= 40:
		return 2
	case data <= 160:
		return 3
	case data <= 320:
		return 4
	}
	return 5
}

func encodePDF417(p payload, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	var words []int
	if p.eci >= 0 {
		words = pdfECI(p.eci)
	}
	words = append(words, pdfCodewords(p.data)...)
	n := len(words) + 1
	level := pdfLevel(n)
	if o.ECC != "" {
		level, _ = strconv.Atoi(o.ECC)
	}
	ec := 2 << level
	total := n + ec
	cols, rows := 0, 0
	for c := 1; c <= 30; c++ {
		if o.Columns > 0 && c != o.Columns {
			continue
		}
		r := max(3, (total+c-1)/c)
		if r > 90 || r*c > 928 {
			continue
		}
		if cols == 0 || abs(17*c+69-6*r) < abs(17*cols+69-6*rows) {
			cols, rows = c, r
		}
	}
	if cols == 0 {
		return nil, ProblemCapacity
	}
	all := append([]int{rows*cols - ec}, words...)
	for len(all) < rows*cols-ec {
		all = append(all, pdfLatchText)
	}
	all = append(all, pdfECWords(all, ec)...)
	width := 17*cols + 69
	m := newMatrix(rows, width)
	put := func(r, c, v, bits int) int {
		for b := bits - 1; b >= 0; b-- {
			m.set(r, c, v>>b&1 == 1)
			c++
		}
		return c
	}
	c1, c2, c3 := (rows-1)/3, level*3+(rows-1)%3, cols-1
	for r := range rows {
		k := r / 3 * 30
		cluster := r % 3
		left := k + [3]int{c1, c2, c3}[cluster]
		right := k + [3]int{c3, c1, c2}[cluster]
		row := append(append([]int{left}, all[r*cols:(r+1)*cols]...), right)
		c := put(r, 0, 0x1fea8, 17)
		for _, w := range row {
			c = put(r, c, int(pdfPatterns[cluster*929+w])<<1, 17)
		}
		put(r, c, 0x3fa29, 18)
	}
	m.Quiet, m.RowHeight = 2, 3
	m.Size, m.ECC, m.ECI = fmt.Sprintf("%dx%d", cols, rows), strconv.Itoa(level), p.eci
	return m, ""
}
