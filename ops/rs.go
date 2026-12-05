package ops

import "sync"

type galois struct {
	exp, log []uint16
}

func newGalois(poly, size int) *galois {
	g := &galois{exp: make([]uint16, 2*size), log: make([]uint16, size)}
	x := 1
	for i := range size - 1 {
		g.exp[i] = uint16(x)
		g.log[x] = uint16(i)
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
	return int(g.exp[int(g.log[a])+int(g.log[b])])
}

type rsKey struct {
	g        *galois
	n, first int
}

var generators sync.Map

func (g *galois) generator(n, first int) []int {
	if v, ok := generators.Load(rsKey{g, n, first}); ok {
		p, _ := v.([]int)
		return p
	}
	p := []int{1}
	for i := range n {
		root := int(g.exp[(first+i)%(len(g.log)-1)])
		q := make([]int, len(p)+1)
		for j, c := range p {
			q[j] ^= c
			q[j+1] ^= g.mul(c, root)
		}
		p = q
	}
	logs := make([]int, n)
	for j, c := range p[1:] {
		logs[j] = -1
		if c != 0 {
			logs[j] = int(g.log[c])
		}
	}
	generators.Store(rsKey{g, n, first}, logs)
	return logs
}

func (g *galois) rsEncode(data []int, n, first int) []int {
	logGen := g.generator(n, first)
	r := make([]int, n)
	for _, d := range data {
		f := d ^ r[0]
		copy(r, r[1:])
		r[n-1] = 0
		if f != 0 {
			lf := int(g.log[f])
			for j, lc := range logGen {
				if lc >= 0 {
					r[j] ^= int(g.exp[lf+lc])
				}
			}
		}
	}
	return r
}

var (
	gfQR     = lazy[*galois]{build: func() *galois { return newGalois(0x11d, 256) }}
	gfDM     = lazy[*galois]{build: func() *galois { return newGalois(0x12d, 256) }}
	gfHanXin = lazy[*galois]{build: func() *galois { return newGalois(0x163, 256) }}
	gf16     = lazy[*galois]{build: func() *galois { return newGalois(0x13, 16) }}
	gf64     = lazy[*galois]{build: func() *galois { return newGalois(0x43, 64) }}
	gf1024   = lazy[*galois]{build: func() *galois { return newGalois(0x409, 1024) }}
	gf4096   = lazy[*galois]{build: func() *galois { return newGalois(0x1069, 4096) }}
)
