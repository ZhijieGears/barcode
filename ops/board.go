package ops

import "math/bits"

const boardPad = 4

// bitLine is a row or a column of at most 256-2*boardPad modules, module i at bit i+boardPad, dark 1. Its words
// are fields, not an array, so that the compiler keeps them in registers (it does so for structs of up to four
// fields and arrays of one element: CanSSA in cmd/compile/internal/ssa/value.go, Go 1.27).
type bitLine struct{ w0, w1, w2, w3 uint64 }

func (x bitLine) shr(k uint) bitLine {
	return bitLine{x.w0>>k | x.w1<<(64-k), x.w1>>k | x.w2<<(64-k), x.w2>>k | x.w3<<(64-k), x.w3 >> k}
}

func (x bitLine) shl(k uint) bitLine {
	return bitLine{x.w0 << k, x.w1<<k | x.w0>>(64-k), x.w2<<k | x.w1>>(64-k), x.w3<<k | x.w2>>(64-k)}
}

func (x bitLine) and(y bitLine) bitLine {
	return bitLine{x.w0 & y.w0, x.w1 & y.w1, x.w2 & y.w2, x.w3 & y.w3}
}

func (x bitLine) or(y bitLine) bitLine {
	return bitLine{x.w0 | y.w0, x.w1 | y.w1, x.w2 | y.w2, x.w3 | y.w3}
}

func (x bitLine) xor(y bitLine) bitLine {
	return bitLine{x.w0 ^ y.w0, x.w1 ^ y.w1, x.w2 ^ y.w2, x.w3 ^ y.w3}
}
func (x bitLine) not() bitLine { return bitLine{^x.w0, ^x.w1, ^x.w2, ^x.w3} }

func (x bitLine) andNot(y bitLine) bitLine {
	return bitLine{x.w0 &^ y.w0, x.w1 &^ y.w1, x.w2 &^ y.w2, x.w3 &^ y.w3}
}

func (x bitLine) count() int {
	return bits.OnesCount64(x.w0) + bits.OnesCount64(x.w1) + bits.OnesCount64(x.w2) + bits.OnesCount64(x.w3)
}

func (x *bitLine) word(i int) *uint64 {
	switch i >> 6 {
	case 0:
		return &x.w0
	case 1:
		return &x.w1
	case 2:
		return &x.w2
	}
	return &x.w3
}

func (x *bitLine) set(i int, v bool) {
	i += boardPad
	if v {
		*x.word(i) |= 1 << (i & 63)
	} else {
		*x.word(i) &^= 1 << (i & 63)
	}
}

func span(from, to int) bitLine {
	var x bitLine
	for w := range 4 {
		lo, hi := max(from+boardPad-64*w, 0), min(to+boardPad-64*w, 64)
		if lo < hi {
			*x.word(64 * w) = (^uint64(0) >> (64 - (hi - lo))) << lo
		}
	}
	return x
}

func (x bitLine) same() bitLine { return x.xor(x.shr(1)).not() }

type board struct {
	n          int
	rows, cols []bitLine
}

func newBoard(n int) *board {
	return &board{n: n, rows: make([]bitLine, n), cols: make([]bitLine, n)}
}

func boardOf(n int, on []bool) *board {
	b := newBoard(n)
	for r := range n {
		for c, v := range on[r*n : (r+1)*n] {
			if v {
				b.rows[r].set(c, true)
				b.cols[c].set(r, true)
			}
		}
	}
	return b
}

func (b *board) set(r, c int, v bool) {
	b.rows[r].set(c, v)
	b.cols[c].set(r, v)
}

type maskPattern struct{ rows, cols []bitLine }

func maskPatternOf(n, period int, on func(r, c int) bool) maskPattern {
	p := maskPattern{make([]bitLine, period), make([]bitLine, period)}
	for r := range period {
		for c := range n {
			if on(r, c) {
				p.rows[r].set(c, true)
			}
			if on(c, r) {
				p.cols[r].set(c, true)
			}
		}
	}
	return p
}

func (dst *board) masked(base *board, flip maskPattern, data *board) {
	period := len(flip.rows)
	for i := range base.n {
		dst.rows[i] = base.rows[i].xor(flip.rows[i%period].and(data.rows[i]))
		dst.cols[i] = base.cols[i].xor(flip.cols[i%period].and(data.cols[i]))
	}
}

func maskBoards(m *Matrix) (base, data, b *board) {
	n := m.Rows
	base, data, b = boardOf(n, m.Dark), boardOf(n, m.Func), newBoard(n)
	all := span(0, n)
	for i := range n {
		data.rows[i] = all.andNot(data.rows[i])
		data.cols[i] = all.andNot(data.cols[i])
	}
	return base, data, b
}
