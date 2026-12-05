package compare

import (
	"image"
	"image/draw"
	_ "image/jpeg"
	_ "image/png"
	"math"
	"math/rand/v2"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
)

// symbolValue is a value the reading parts draw: the symbology, the value and the text a reader gives back.
type symbolValue struct {
	symbology, value, want, ecc string
	addCheck                    bool
}

func (v symbolValue) gtin() string {
	if v.symbology == "upc-e" {
		return upcEToGTIN13(v.want)
	}
	return v.want
}

// readValues are the encodable cases of tests/cases that every reader reports alike: no GS1 (readers give the
// element string in different forms), no add-ons, no Code 39 full ASCII and no Han Xin (no candidate reads them),
// and ITF of at least 6 digits (readers refuse shorter ITF to avoid false reads).
func readValues() []symbolValue {
	var out []symbolValue
	for _, in := range linearInputs("code128", "ean-13", "upc-a", "ean-8", "upc-e", "code39", "itf", "itf-14")() {
		if strings.Contains(in.Value, "+") || (strings.HasPrefix(in.Symbology, "itf") && len(in.Want) < 6) {
			continue
		}
		out = append(out, symbolValue{symbology: in.Symbology, value: in.Value, want: in.Want, addCheck: in.AddCheck})
	}
	for _, in := range matrixInputs("qr", "datamatrix", "pdf417", "aztec")() {
		out = append(out, symbolValue{symbology: in.Symbology, value: in.Value, want: in.Want, ecc: in.ECC})
	}
	return out
}

// symbolBitmap draws a value's modules, dark 1, with each symbology's quiet zone; linear symbols get bars a quarter
// of their width high (at least 30 modules).
func symbolBitmap(v symbolValue) [][]bool {
	if l, p := ops.EncodeLinear(gen.EncodeLinearRequestSymbology(v.symbology), v.value, ops.LinearOptions{AddCheck: v.addCheck}); v.ecc == "" {
		if p != "" {
			return nil
		}
		w := l.Quiet[0] + len(l.Bars) + l.Quiet[1]
		h := max(30, w/4)
		rows := make([][]bool, h+20)
		for y := range rows {
			rows[y] = make([]bool, w)
			if y < 10 || y >= h+10 {
				continue
			}
			for x, b := range l.Bars {
				rows[y][l.Quiet[0]+x] = b == 1
			}
		}
		return rows
	}
	o := ops.MatrixOptions{Symbology: gen.EncodeMatrixRequestSymbology(v.symbology), ECC: v.ecc, Mask: -1, ECI: -1}
	m, p := ops.EncodeMatrix(v.value, o)
	if p != "" {
		return nil
	}
	q := max(m.Quiet, 2)
	rows := make([][]bool, m.Rows*m.RowHeight+2*q)
	for y := range rows {
		rows[y] = make([]bool, m.Cols+2*q)
		r := (y - q) / m.RowHeight
		if y < q || r >= m.Rows {
			continue
		}
		for c := range m.Cols {
			rows[y][q+c] = m.Dark[r*m.Cols+c]
		}
	}
	return rows
}

// scene is a grey image with the symbols drawn into it; place maps a point of the image to a point of the
// symbol plane (inverse mapping), in symbol pixels.
type scene struct {
	img *image.Gray
	rng *rand.Rand
}

func newScene(w, h int, seed uint64) *scene {
	s := &scene{img: image.NewGray(image.Rect(0, 0, w, h)), rng: rand.New(rand.NewPCG(seed, 1))} //nolint:gosec // reproducible test images
	for i := range s.img.Pix {
		s.img.Pix[i] = 200
	}
	return s
}

// draw puts a symbol of px pixels per module with its centre at (cx, cy), turned by angle radians, with the far
// side shrunk to 1-tilt of the near one (a view at an angle); each pixel averages four samples.
func (s *scene) draw(bm [][]bool, px, cx, cy, angle, tilt float64) {
	sh, sw := float64(len(bm))*px, float64(len(bm[0]))*px
	cos, sin := math.Cos(angle), math.Sin(angle)
	// The symbol plane leans back about its horizontal axis: a symbol point (u, v) shows at (u, v)/(1 + c*v), so
	// the far (top) edge is 1-tilt as wide as the near one and straight lines stay straight.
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
	b := s.img.Bounds()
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
			p := float64(s.img.Pix[y*s.img.Stride+x])
			ink := 235 - sum/float64(n)*205
			s.img.Pix[y*s.img.Stride+x] = uint8(math.Round((p*float64(4-n) + ink*float64(n)) / 4))
		}
	}
}

func (s *scene) blur(sigma float64) {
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
	w, h := s.img.Rect.Dx(), s.img.Rect.Dy()
	src := make([]float64, w*h)
	for i, p := range s.img.Pix {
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
			s.img.Pix[y*w+x] = uint8(math.Round(v))
		}
	}
}

// glare brightens towards white around (cx, cy): strength at the centre, falling off with a Gaussian of radius r.
func (s *scene) glare(cx, cy, r, strength float64) {
	w, h := s.img.Rect.Dx(), s.img.Rect.Dy()
	for y := range h {
		for x := range w {
			dx, dy := float64(x)-cx, float64(y)-cy
			a := strength * math.Exp(-(dx*dx+dy*dy)/(2*r*r))
			p := float64(s.img.Pix[y*w+x])
			s.img.Pix[y*w+x] = uint8(math.Round(p + (255-p)*a))
		}
	}
}

// noise adds Gaussian sensor noise of the given standard deviation.
func (s *scene) noise(sd float64) {
	for i, p := range s.img.Pix {
		s.img.Pix[i] = uint8(min(max(math.Round(float64(p)+s.rng.NormFloat64()*sd), 0), 255))
	}
}

// pxFor is the module size that makes a symbol about size pixels across its larger side.
func pxFor(bm [][]bool, size float64) float64 {
	return max(2, size/float64(max(len(bm), len(bm[0]))))
}

// sceneSize fits a symbol of px pixels per module turned any way, with a margin: at least 640 by 480.
func sceneSize(bm [][]bool, px float64) (w, h int) {
	d := math.Hypot(float64(len(bm)), float64(len(bm[0]))) * px
	return max(640, int(d)+80), max(480, int(d)+80)
}

type condition struct {
	size float64
	draw func(s *scene, bm [][]bool, px float64, i int)
}

func singleInputs(seed uint64, cond condition) func() []Input {
	return func() []Input {
		var out []Input
		for i, v := range readValues() {
			bm := symbolBitmap(v)
			if bm == nil {
				continue
			}
			px := pxFor(bm, cond.size)
			w, h := sceneSize(bm, px)
			s := newScene(w, h, seed+uint64(i)) //nolint:gosec // an index
			cond.draw(s, bm, px, i)
			s.noise(3)
			out = append(out, Input{Symbology: v.symbology, Value: v.value, Image: s.img, Want: readWant([]string{v.gtin()})})
		}
		return out
	}
}

var (
	clearImages = singleInputs(100, condition{360, func(s *scene, bm [][]bool, px float64, i int) {
		s.draw(bm, px, s.cx(), s.cy(), 0, 0)
	}})
	blurredImages = singleInputs(200, condition{360, func(s *scene, bm [][]bool, px float64, i int) {
		s.draw(bm, px, s.cx(), s.cy(), 0, 0)
		s.blur([]float64{0.3, 0.45, 0.6}[i%3] * px)
	}})
	tiltedImages = singleInputs(300, condition{340, func(s *scene, bm [][]bool, px float64, i int) {
		angle := []float64{10, 25, 40, 70, 100, 160}[i%6] * math.Pi / 180
		s.draw(bm, px, s.cx(), s.cy(), angle, []float64{0.15, 0.25, 0.35}[i%3])
	}})
	glaredImages = singleInputs(400, condition{360, func(s *scene, bm [][]bool, px float64, i int) {
		s.draw(bm, px, s.cx(), s.cy(), 0, 0)
		size := float64(max(len(bm), len(bm[0]))) * px
		off := []float64{-0.15, 0.1, 0.2}[i%3] * size
		s.glare(s.cx()+off, s.cy()-off/2, size*[]float64{0.1, 0.15, 0.2}[i%3], []float64{0.7, 0.8, 0.9}[i%3])
	}})
)

func (s *scene) cx() float64 { return float64(s.img.Rect.Dx()) / 2 }
func (s *scene) cy() float64 { return float64(s.img.Rect.Dy()) / 2 }

// multiImages draw four symbols of different values in the quarters of one image, each slightly turned.
func multiImages() []Input {
	vs := readValues()
	var out []Input
	for k := 0; k+4 <= len(vs); k += 4 {
		s := newScene(1280, 960, 500+uint64(k)) //nolint:gosec // an index
		var wants []string
		for j, v := range vs[k : k+4] {
			bm := symbolBitmap(v)
			if bm == nil {
				continue
			}
			cx, cy := 320+640*float64(j%2), 240+480*float64(j/2)
			s.draw(bm, min(pxFor(bm, 300), 560/float64(len(bm[0]))), cx, cy, []float64{-8, 5, 12, -3}[j]*math.Pi/180, 0)
			wants = append(wants, v.gtin())
		}
		s.noise(3)
		out = append(out, Input{Symbology: "multi", Image: s.img, Want: readWant(wants)})
	}
	return out
}

// photoImages are the ZXing blackbox photographs in bench/images/zxing with their expected texts.
func photoImages() []Input {
	dir := filepath.Join("..", "images", "zxing")
	sets, err := os.ReadDir(dir)
	if err != nil {
		panic(err)
	}
	var out []Input
	for _, set := range sets {
		if !set.IsDir() {
			continue
		}
		files, err := filepath.Glob(filepath.Join(dir, set.Name(), "*.png"))
		if err != nil {
			panic(err)
		}
		slices.Sort(files)
		for _, f := range files {
			want, err := os.ReadFile(strings.TrimSuffix(f, ".png") + ".txt")
			if err != nil {
				panic(err)
			}
			out = append(out, Input{
				Symbology: set.Name(), Value: filepath.Base(f), Image: loadGray(f), Want: readWant([]string{string(want)}),
				Partial: true,
			})
		}
	}
	return out
}

func loadGray(path string) *image.Gray {
	f, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer f.Close()
	img, _, err := image.Decode(f)
	if err != nil {
		panic(err)
	}
	g := image.NewGray(img.Bounds())
	draw.Draw(g, g.Rect, img, img.Bounds().Min, draw.Src)
	return g
}

// readWant is the order-free form of the texts an image holds, as compared with what a reader found; a UPC-A
// text counts as the EAN-13 text with a leading 0, which readers report either way.
func readWant(texts []string) string {
	norm := make([]string, len(texts))
	for i, t := range texts {
		if len(t) == 12 && strings.Trim(t, "0123456789") == "" {
			t = "0" + t
		}
		norm[i] = t
	}
	slices.Sort(norm)
	return strings.Join(norm, "\x00")
}
