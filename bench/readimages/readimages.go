// Package readimages draws the inputs of the read parts: every valid encode case of the linear and matrix symbologies
// the Gear writes, drawn by the Gear's encoder into scenes (tests/make/scene) clear, blurred, tilted or with glare,
// four to an image, and the photos of ZXing's blackbox tests in ../images/zxing (zxing/zxing c89b958f, Apache-2.0).
package readimages

import (
	"image"
	"image/draw"
	_ "image/jpeg"
	_ "image/png"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
	"github.com/ZhijieGears/barcode/tests/make/gs1"
	"github.com/ZhijieGears/barcode/tests/make/scene"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type symbolValue struct {
	symbology, value, want, ecc string
	addCheck                    bool
}

func (v symbolValue) gtin() string {
	if v.symbology == "upc-e" {
		return gs1.UPCEToGTIN13(v.want)
	}
	return v.want
}

func readValues() []symbolValue {
	var out []symbolValue
	for _, c := range value.Cases("encode-linear.json") {
		in := value.LinearOf(c)
		if !value.PlainLinear(c) || !slices.Contains([]string{"code128", "ean-13", "upc-a", "ean-8", "upc-e", "code39", "itf", "itf-14"}, in.Symbology) ||
			strings.Contains(in.Value, "+") || (strings.HasPrefix(in.Symbology, "itf") && len(in.Data) < 6) {
			continue
		}
		out = append(out, symbolValue{symbology: in.Symbology, value: in.Value, want: in.Data, addCheck: in.AddCheck})
	}
	for _, c := range value.Cases("encode-matrix.json") {
		in := value.MatrixOf(c)
		if value.PlainMatrix(c) && slices.Contains([]string{"qr", "datamatrix", "pdf417", "aztec"}, in.Symbology) {
			out = append(out, symbolValue{symbology: in.Symbology, value: in.Value, want: in.Value, ecc: in.ECC})
		}
	}
	return out
}

func symbolBitmap(v symbolValue) [][]bool {
	if sym := gen.EncodeLinearRequestSymbology(v.symbology); sym.Validate() == nil {
		l, p := ops.EncodeLinear(sym, v.value, ops.LinearOptions{AddCheck: v.addCheck})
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

func pxFor(bm [][]bool, size float64) float64 {
	return max(2, size/float64(max(len(bm), len(bm[0]))))
}

func sceneSize(bm [][]bool, px float64) (w, h int) {
	d := math.Hypot(float64(len(bm)), float64(len(bm[0]))) * px
	return max(640, int(d)+80), max(480, int(d)+80)
}

type condition struct {
	size float64
	draw func(s *scene.Scene, bm [][]bool, px float64, i int)
}

func singleInputs(seed uint64, cond condition) func() []map[string]any {
	return func() []map[string]any {
		var out []map[string]any
		for i, v := range readValues() {
			bm := symbolBitmap(v)
			if bm == nil {
				continue
			}
			px := pxFor(bm, cond.size)
			w, h := sceneSize(bm, px)
			s := scene.New(w, h, seed+uint64(i))
			cond.draw(s, bm, px, i)
			s.Noise(3)
			out = append(out, input(v.symbology, v.value, s.Img, Want([]string{v.gtin()}), false))
		}
		return out
	}
}

var (
	Clear = singleInputs(100, condition{360, func(s *scene.Scene, bm [][]bool, px float64, i int) {
		s.Draw(bm, px, s.CX(), s.CY(), 0, 0)
	}})
	Blurred = singleInputs(200, condition{360, func(s *scene.Scene, bm [][]bool, px float64, i int) {
		s.Draw(bm, px, s.CX(), s.CY(), 0, 0)
		s.Blur([]float64{0.3, 0.45, 0.6}[i%3] * px)
	}})
	Tilted = singleInputs(300, condition{340, func(s *scene.Scene, bm [][]bool, px float64, i int) {
		angle := []float64{10, 25, 40, 70, 100, 160}[i%6] * math.Pi / 180
		s.Draw(bm, px, s.CX(), s.CY(), angle, []float64{0.15, 0.25, 0.35}[i%3])
	}})
	Glared = singleInputs(400, condition{360, func(s *scene.Scene, bm [][]bool, px float64, i int) {
		s.Draw(bm, px, s.CX(), s.CY(), 0, 0)
		size := float64(max(len(bm), len(bm[0]))) * px
		off := []float64{-0.15, 0.1, 0.2}[i%3] * size
		s.Glare(s.CX()+off, s.CY()-off/2, size*[]float64{0.1, 0.15, 0.2}[i%3], []float64{0.7, 0.8, 0.9}[i%3])
	}})
)

func Multi() []map[string]any {
	vs := readValues()
	var out []map[string]any
	for k := 0; k+4 <= len(vs); k += 4 {
		s := scene.New(1280, 960, 500+uint64(k))
		var wants []string
		for j, v := range vs[k : k+4] {
			bm := symbolBitmap(v)
			if bm == nil {
				continue
			}
			cx, cy := 320+640*float64(j%2), 240+480*float64(j/2)
			s.Draw(bm, min(pxFor(bm, 300), 560/float64(len(bm[0]))), cx, cy, []float64{-8, 5, 12, -3}[j]*math.Pi/180, 0)
			wants = append(wants, v.gtin())
		}
		s.Noise(3)
		out = append(out, input("multi", "", s.Img, Want(wants), false))
	}
	return out
}

func Photos() []map[string]any {
	dir := filepath.Join(value.Root(), "bench", "images", "zxing")
	sets, err := os.ReadDir(dir)
	if err != nil {
		panic(err)
	}
	var out []map[string]any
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
			out = append(out, input(set.Name(), filepath.Base(f), loadGray(f), Want([]string{string(want)}), true))
		}
	}
	return out
}

func loadGray(path string) *image.Gray {
	f, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer func() { _ = f.Close() }()
	img, _, err := image.Decode(f)
	if err != nil {
		panic(err)
	}
	g := image.NewGray(img.Bounds())
	draw.Draw(g, g.Rect, img, img.Bounds().Min, draw.Src)
	return g
}

// input is a read case: the image, the texts it holds (Want) and whether reading some of them counts (Partial, the
// photos, where several symbols of one image are not all meant to be read).
func input(symbology, v string, img *image.Gray, want string, partial bool) map[string]any {
	return map[string]any{"symbology": symbology, "value": v, "image": img, "want": want, "partial": partial}
}

// Want is how a read case's texts compare: a 12-digit number as the GTIN-13 with a leading 0, sorted, NUL between.
func Want(texts []string) string {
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
