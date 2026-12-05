package ops

type bitWriter struct{ bits []byte }

func (w *bitWriter) put(v, n int) {
	for i := n - 1; i >= 0; i-- {
		w.bits = append(w.bits, byte(v>>i&1))
	}
}

func (w *bitWriter) len() int { return len(w.bits) }

func (w *bitWriter) bytes() []int {
	out := make([]int, (len(w.bits)+7)/8)
	for i, b := range w.bits {
		out[i/8] |= int(b) << (7 - i%8)
	}
	return out
}

func (w *bitWriter) bits4() []int {
	out := make([]int, len(w.bits)/4)
	for i, b := range w.bits {
		out[i/4] |= int(b) << (3 - i%4)
	}
	return out
}
