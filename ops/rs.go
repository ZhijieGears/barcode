package ops

import "sync"

type galois struct {
	exp, log []int
	size     int
}

func newGalois(poly, size int) *galois {
	g := &galois{exp: make([]int, 2*size), log: make([]int, size), size: size}
	x := 1
	for i := range size - 1 {
		g.exp[i] = x
		g.log[x] = i
		x <<= 1
		if x >= size {
			x ^= poly
		}
	}
	for i := size - 1; i < 2*size; i++ {
		g.exp[i] = g.exp[i-(size-1)]
	}
	return g
}

func (g *galois) mul(a, b int) int {
	if a == 0 || b == 0 {
		return 0
	}
	return g.exp[g.log[a]+g.log[b]]
}

type rsKey struct {
	g          *galois
	n, first int
}

var generators sync.Map

// generator is the polynomial with roots alpha^first to alpha^(first+n-1), highest degree first without its
// leading 1.
func (g *galois) generator(n, first int) []int {
	if v, ok := generators.Load(rsKey{g, n, first}); ok {
		return v.([]int)
	}
	p := []int{1}
	for i := range n {
		root := g.exp[(first+i)%(g.size-1)]
		q := make([]int, len(p)+1)
		for j, c := range p {
			q[j] ^= c
			q[j+1] ^= g.mul(c, root)
		}
		p = q
	}
	generators.Store(rsKey{g, n, first}, p[1:])
	return p[1:]
}

// rsEncode gives n check words for data, the remainder of data(x) * x^n divided by the generator.
func (g *galois) rsEncode(data []int, n, first int) []int {
	gen := g.generator(n, first)
	r := make([]int, n)
	for _, d := range data {
		f := d ^ r[0]
		copy(r, r[1:])
		r[n-1] = 0
		if f != 0 {
			lf := g.log[f]
			for j, c := range gen {
				if c != 0 {
					r[j] ^= g.exp[lf+g.log[c]]
				}
			}
		}
	}
	return r
}

var (
	gfQR     = newGalois(0x11d, 256)
	gfDM     = newGalois(0x12d, 256)
	gfHanXin = newGalois(0x163, 256)
	gf16     = newGalois(0x13, 16)
	gf64     = newGalois(0x43, 64)
	gf1024   = newGalois(0x409, 1024)
	gf4096   = newGalois(0x1069, 4096)
)
