package ops

import (
	"math/rand/v2"
	"slices"
	"testing"
)

// refPenalty scores a masked symbol by the rules of ISO/IEC 18004:2015 section 7.8.3.1 (N1 = 3, N2 = 3, N3 = 40,
// N4 = 10).
func refPenalty(m *Matrix, t []bool) int {
	n := m.Rows
	d := m.Dark
	for r := range n {
		for c := range n {
			t[c*n+r] = d[r*n+c]
		}
	}
	score := 0
	for r := range n {
		score += refPenaltyLine(d[r*n : (r+1)*n])
		score += refPenaltyLine(t[r*n : (r+1)*n])
	}
	dark := 0
	for r := range n {
		row := d[r*n : (r+1)*n]
		for c, v := range row {
			if v {
				dark++
			}
			if r+1 < n && c+1 < n && row[c+1] == v && d[(r+1)*n+c] == v && d[(r+1)*n+c+1] == v {
				score += 3
			}
		}
	}
	score += abs(dark*20-n*n*10) / (n * n) * 10
	return score
}

func refPenaltyLine(line []bool) int {
	n := len(line)
	score := 0
	run := 1
	for c := 1; c <= n; c++ {
		if c < n && line[c] == line[c-1] {
			run++
			continue
		}
		if run >= 5 {
			score += 3 + run - 5
		}
		run = 1
	}
	light := func(from, to int) bool {
		for k := max(from, 0); k < min(to, n); k++ {
			if line[k] {
				return false
			}
		}
		return true
	}
	for c := 0; c+7 <= n; c++ {
		if line[c] && !line[c+1] && line[c+2] && line[c+3] && line[c+4] && !line[c+5] && line[c+6] &&
			(light(c-4, c) || light(c+7, c+11)) {
			score += 40
		}
	}
	return score
}

func refHxPenalty(m *Matrix, t []bool) int {
	n := m.Rows
	for r := range n {
		for c := range n {
			t[c*n+r] = m.Dark[r*n+c]
		}
	}
	score := 0
	for a := range n {
		score += refHxPenaltyLine(m.Dark[a*n : (a+1)*n])
		score += refHxPenaltyLine(t[a*n : (a+1)*n])
	}
	return score
}

func refHxPenaltyLine(line []bool) int {
	n := len(line)
	score := 0
	clear := func(from, step int) bool {
		for k := range 3 {
			p := from + step*k
			if p < 0 || p >= n {
				return true
			}
			if line[p] {
				return false
			}
		}
		return true
	}
	for b := 0; b <= n-7; b++ {
		if !line[b] || line[b+1] == line[b+5] || !line[b+2] || line[b+3] || !line[b+4] || !line[b+6] {
			continue
		}
		if clear(b-1, -1) || clear(b+7, 1) {
			score += 50
		}
		b++
	}
	run := 0
	state := false
	for _, v := range line {
		if v == state {
			run++
			continue
		}
		if run >= 3 {
			score += 4 * run
		}
		run, state = 1, v
	}
	if run >= 3 {
		score += 4 * run
	}
	return score
}

func randomSymbol(rng *rand.Rand, n int) *Matrix {
	m := &Matrix{Rows: n, Cols: n, Dark: make([]bool, n*n), Func: make([]bool, n*n)}
	p := rng.Float64()
	for i := range m.Dark {
		m.Dark[i], m.Func[i] = rng.Float64() < p, rng.IntN(5) == 0
	}
	for range 8 {
		pat := [][]bool{
			{true, false, true, true, true, false, true},
			{true, false, true, false, true, true, true},
			{true, true, true, false, true, false, true},
		}[rng.IntN(3)]
		r, c := rng.IntN(n), rng.IntN(n-6)
		copy(m.Dark[r*n+c:], pat)
	}
	return m
}

func TestQRBoardScoresAsModules(t *testing.T) {
	rng := rand.New(rand.NewPCG(1, 2))
	for range 150 {
		n := 21 + 4*rng.IntN(40)
		m := randomSymbol(rng, n)
		base, data, b := maskBoards(m)
		for k := range 8 {
			masked := &Matrix{Rows: n, Cols: n, Dark: slices.Clone(m.Dark), Func: m.Func}
			qrApplyMask(masked, k)
			b.masked(base, qrMasks.get()[k], data)
			if got, want := penalty(b), refPenalty(masked, make([]bool, n*n)); got != want {
				t.Fatalf("n=%d mask %d: board %d, modules %d", n, k, got, want)
			}
		}
	}
}

func TestHanXinBoardScoresAsModules(t *testing.T) {
	rng := rand.New(rand.NewPCG(3, 4))
	for range 150 {
		n := 23 + 2*rng.IntN(84)
		m := randomSymbol(rng, n)
		base, data, b := maskBoards(m)
		for k := range 4 {
			masked := &Matrix{Rows: n, Cols: n, Dark: slices.Clone(m.Dark), Func: m.Func}
			hxMask(masked, k)
			flip := maskPatternOf(n, n, func(y, x int) bool { return hxMaskBit(k, y, x) })
			if k < 3 {
				flip = hxMasks.get()[k]
			}
			b.masked(base, flip, data)
			if got, want := hxPenalty(b), refHxPenalty(masked, make([]bool, n*n)); got != want {
				t.Fatalf("n=%d mask %d: board %d, modules %d", n, k, got, want)
			}
		}
	}
}
