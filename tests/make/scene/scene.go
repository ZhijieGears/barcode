package scene

import (
	"image"
	"math"
	"math/rand/v2"
)

type Scene struct {
	Img *image.Gray
	rng *rand.Rand
}

func New(w, h int, seed uint64) *Scene {
	s := &Scene{Img: image.NewGray(image.Rect(0, 0, w, h)), rng: rand.New(rand.NewPCG(seed, 1))} //nolint:gosec // seeded noise, so that the drawn images repeat
	for i := range s.Img.Pix {
		s.Img.Pix[i] = 200
	}
	return s
}

func (s *Scene) CX() float64 { return float64(s.Img.Rect.Dx()) / 2 }
func (s *Scene) CY() float64 { return float64(s.Img.Rect.Dy()) / 2 }

func (s *Scene) Draw(bm [][]bool, px, cx, cy, angle, tilt float64) {
	sh, sw := float64(len(bm))*px, float64(len(bm[0]))*px
	cos, sin := math.Cos(angle), math.Sin(angle)
	c := tilt / (2 - tilt) / (sh / 2)
	at := func(x, y float64) float64 {
		dx, dy := x-cx, y-cy
		X, Y := dx*cos+dy*sin, -dx*sin+dy*cos
		d := 1 - c*Y
		if d <= 0 {
			return -1
		}
		v := Y / d
		u := X * (1 + c*v)
		su, sv := u+sw/2, v+sh/2
		if su < 0 || sv < 0 || su >= sw || sv >= sh {
			return -1
		}
		if bm[int(sv/px)][int(su/px)] {
			return 1
		}
		return 0
	}
	b := s.Img.Bounds()
	for y := b.Min.Y; y < b.Max.Y; y++ {
		for x := b.Min.X; x < b.Max.X; x++ {
			sum, n := 0.0, 0
			for _, o := range [4][2]float64{{0.25, 0.25}, {0.75, 0.25}, {0.25, 0.75}, {0.75, 0.75}} {
				if d := at(float64(x)+o[0], float64(y)+o[1]); d >= 0 {
					sum += d
					n++
				}
			}
			if n == 0 {
				continue
			}
			p := float64(s.Img.Pix[y*s.Img.Stride+x])
			ink := 235 - sum/float64(n)*205
			s.Img.Pix[y*s.Img.Stride+x] = uint8(math.Round((p*float64(4-n) + ink*float64(n)) / 4))
		}
	}
}

func (s *Scene) Blur(sigma float64) {
	r := int(math.Ceil(3 * sigma))
	k := make([]float64, 2*r+1)
	sum := 0.0
	for i := range k {
		d := float64(i - r)
		k[i] = math.Exp(-d * d / (2 * sigma * sigma))
		sum += k[i]
	}
	for i := range k {
		k[i] /= sum
	}
	w, h := s.Img.Rect.Dx(), s.Img.Rect.Dy()
	src := make([]float64, w*h)
	for i, p := range s.Img.Pix {
		src[i] = float64(p)
	}
	tmp := make([]float64, w*h)
	for y := range h {
		for x := range w {
			v := 0.0
			for i, kv := range k {
				v += kv * src[y*w+min(max(x+i-r, 0), w-1)]
			}
			tmp[y*w+x] = v
		}
	}
	for y := range h {
		for x := range w {
			v := 0.0
			for i, kv := range k {
				v += kv * tmp[min(max(y+i-r, 0), h-1)*w+x]
			}
			s.Img.Pix[y*w+x] = uint8(math.Round(v))
		}
	}
}

func (s *Scene) Glare(cx, cy, r, strength float64) {
	w, h := s.Img.Rect.Dx(), s.Img.Rect.Dy()
	for y := range h {
		for x := range w {
			dx, dy := float64(x)-cx, float64(y)-cy
			a := strength * math.Exp(-(dx*dx+dy*dy)/(2*r*r))
			p := float64(s.Img.Pix[y*w+x])
			s.Img.Pix[y*w+x] = uint8(math.Round(p + (255-p)*a))
		}
	}
}

func (s *Scene) Noise(sd float64) {
	for i, p := range s.Img.Pix {
		s.Img.Pix[i] = uint8(min(max(math.Round(float64(p)+s.rng.NormFloat64()*sd), 0), 255))
	}
}
