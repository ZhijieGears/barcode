package ops

import (
	"bytes"
	"encoding/base64"
	"fmt"
	"image"
	"image/color"
	"image/draw"
	"image/png"
	"math"
	"strconv"
	"strings"

	xdraw "golang.org/x/image/draw"
	"golang.org/x/image/font"
	"golang.org/x/image/font/gofont/gomono"
	"golang.org/x/image/font/sfnt"
	"golang.org/x/image/math/fixed"
	"golang.org/x/image/vector"

	"github.com/ZhijieGears/barcode/gen"
)

type Style struct {
	ModulePx   int
	Color      color.RGBA
	Background color.RGBA
}

func StyleOf(r gen.OptRender) (Style, []gen.RenderFormatsItem, error) {
	s := Style{ModulePx: r.Value.ModulePx.Or(4)}
	var err error
	if s.Color, err = parseColor(r.Value.Color.Or("#000000")); err != nil {
		return s, nil, err
	}
	if s.Background, err = parseColor(r.Value.Background.Or("#FFFFFF")); err != nil {
		return s, nil, err
	}
	// ISO/IEC 15416: symbol contrast grade C needs at least 40% between the reflectances.
	if sc := luminance(s.Background) - luminance(s.Color); sc < 0.40 {
		return s, nil, &RequestError{Detail: fmt.Sprintf("symbol contrast %.0f%% between color and background is below 40%%", sc*100)}
	}
	return s, r.Value.Formats, nil
}

func parseColor(h string) (color.RGBA, error) {
	v, err := strconv.ParseUint(strings.TrimPrefix(h, "#"), 16, 32)
	if err != nil || len(h) != 7 {
		return color.RGBA{}, &RequestError{Detail: "colour " + h + " is not #RRGGBB"}
	}
	return color.RGBA{R: uint8(v >> 16), G: uint8(v >> 8), B: uint8(v), A: 255}, nil //nolint:gosec // 24 bits, parsed above
}

// luminance is the relative luminance of an sRGB colour, WCAG 2.2 "relative luminance".
func luminance(c color.RGBA) float64 {
	lin := func(v uint8) float64 {
		x := float64(v) / 255
		if x <= 0.04045 {
			return x / 12.92
		}
		return math.Pow((x+0.055)/1.055, 2.4)
	}
	return 0.2126*lin(c.R) + 0.7152*lin(c.G) + 0.0722*lin(c.B)
}

type pathOp struct {
	op  byte
	pts [3][2]float64
}

type canvas struct {
	w, h     float64
	rects    [][4]float64
	path     []pathOp
	image    *Logo
	imageBox [4]float64
}

func (c *canvas) rect(x, y, w, h float64) { c.rects = append(c.rects, [4]float64{x, y, w, h}) }

var mono = lazy[*sfnt.Font]{build: func() *sfnt.Font {
	f, err := sfnt.Parse(gomono.TTF)
	if err != nil {
		panic(err)
	}
	return f
}}

func (c *canvas) text(s string, x, y, em float64) {
	f := mono.get()
	var buf sfnt.Buffer
	upem := fixed.I(int(f.UnitsPerEm()))
	scale := em / float64(f.UnitsPerEm())
	width := 0.0
	type glyph struct {
		idx sfnt.GlyphIndex
		adv float64
	}
	var gs []glyph
	for _, r := range s {
		idx, err := f.GlyphIndex(&buf, r)
		if err != nil || idx == 0 {
			idx, _ = f.GlyphIndex(&buf, '?')
		}
		adv, _ := f.GlyphAdvance(&buf, idx, upem, font.HintingNone)
		a := float64(adv) / 64 * scale
		gs = append(gs, glyph{idx, a})
		width += a
	}
	pen := x - width/2
	for _, g := range gs {
		segs, err := f.LoadGlyph(&buf, g.idx, upem, nil)
		if err != nil {
			continue
		}
		for _, sg := range segs {
			var op pathOp
			n := 1
			switch sg.Op {
			case sfnt.SegmentOpMoveTo:
				op.op = 'M'
			case sfnt.SegmentOpLineTo:
				op.op = 'L'
			case sfnt.SegmentOpQuadTo:
				op.op, n = 'Q', 2
			case sfnt.SegmentOpCubeTo:
				op.op, n = 'C', 3
			}
			for k := range n {
				op.pts[k] = [2]float64{pen + float64(sg.Args[k].X)/64*scale, y + float64(sg.Args[k].Y)/64*scale}
			}
			if op.op == 'M' && len(c.path) > 0 {
				c.path = append(c.path, pathOp{op: 'Z'})
			}
			c.path = append(c.path, op)
		}
		if len(segs) > 0 {
			c.path = append(c.path, pathOp{op: 'Z'})
		}
		pen += g.adv
	}
}

func capHeight(em float64) float64 {
	f := mono.get()
	var buf sfnt.Buffer
	m, err := f.Metrics(&buf, fixed.I(int(f.UnitsPerEm())), font.HintingNone)
	if err != nil || m.CapHeight == 0 {
		return 0.7 * em
	}
	return float64(m.CapHeight) / 64 / float64(f.UnitsPerEm()) * em
}

// Go Mono advances 1229 of 2048 units per character (gomono.TTF of golang.org/x/image v0.48.0).
const monoAdvance = 1229.0 / 2048

func num(v float64) string {
	return strconv.FormatFloat(math.Round(v*1000)/1000, 'f', -1, 64)
}

func hexColor(c color.RGBA) string { return fmt.Sprintf("#%02X%02X%02X", c.R, c.G, c.B) }

func (c *canvas) SVG(s Style) string {
	var b strings.Builder
	px := float64(s.ModulePx)
	fmt.Fprintf(&b, `<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 %s %s" shape-rendering="crispEdges">`,
		num(c.w*px), num(c.h*px), num(c.w), num(c.h))
	fmt.Fprintf(&b, `<rect width="%s" height="%s" fill="%s"/>`, num(c.w), num(c.h), hexColor(s.Background))
	if len(c.rects) > 0 {
		fmt.Fprintf(&b, `<path fill="%s" d="`, hexColor(s.Color))
		for _, r := range c.rects {
			fmt.Fprintf(&b, "M%s %sh%sv%sh-%sz", num(r[0]), num(r[1]), num(r[2]), num(r[3]), num(r[2]))
		}
		b.WriteString(`"/>`)
	}
	if len(c.path) > 0 {
		fmt.Fprintf(&b, `<path fill="%s" shape-rendering="geometricPrecision" d="`, hexColor(s.Color))
		for _, op := range c.path {
			b.WriteByte(op.op)
			n := map[byte]int{'M': 1, 'L': 1, 'Q': 2, 'C': 3}[op.op]
			for k := range n {
				if k > 0 {
					b.WriteByte(' ')
				}
				b.WriteString(num(op.pts[k][0]) + " " + num(op.pts[k][1]))
			}
		}
		b.WriteString(`"/>`)
	}
	if c.image != nil {
		fmt.Fprintf(&b, `<image x="%s" y="%s" width="%s" height="%s" preserveAspectRatio="none" href="data:image/png;base64,%s"/>`,
			num(c.imageBox[0]), num(c.imageBox[1]), num(c.imageBox[2]), num(c.imageBox[3]), base64.StdEncoding.EncodeToString(c.image.PNG))
	}
	b.WriteString("</svg>")
	return b.String()
}

const pngLevels = 16

func (c *canvas) PNG(s Style) []byte {
	px := float64(s.ModulePx)
	w, h := int(math.Ceil(c.w*px)), int(math.Ceil(c.h*px))
	pal := make(color.Palette, pngLevels)
	for i := range pngLevels {
		t := float64(i) / (pngLevels - 1)
		mix := func(a, b uint8) uint8 { return uint8(math.Round(float64(a)*(1-t) + float64(b)*t)) }
		pal[i] = color.RGBA{mix(s.Background.R, s.Color.R), mix(s.Background.G, s.Color.G), mix(s.Background.B, s.Color.B), 255}
	}
	img := image.NewPaletted(image.Rect(0, 0, w, h), pal)
	for _, r := range c.rects {
		x0, y0 := int(math.Round(r[0]*px)), int(math.Round(r[1]*px))
		x1, y1 := int(math.Round((r[0]+r[2])*px)), int(math.Round((r[1]+r[3])*px))
		for y := y0; y < y1; y++ {
			row := img.Pix[y*img.Stride:]
			for x := x0; x < x1; x++ {
				row[x] = pngLevels - 1
			}
		}
	}
	if len(c.path) > 0 {
		z := vector.NewRasterizer(w, h)
		for _, op := range c.path {
			p := op.pts
			f := func(k int) (float32, float32) { return float32(p[k][0] * px), float32(p[k][1] * px) }
			switch op.op {
			case 'M':
				z.MoveTo(f(0))
			case 'L':
				z.LineTo(f(0))
			case 'Q':
				x1, y1 := f(0)
				x2, y2 := f(1)
				z.QuadTo(x1, y1, x2, y2)
			case 'C':
				x1, y1 := f(0)
				x2, y2 := f(1)
				x3, y3 := f(2)
				z.CubeTo(x1, y1, x2, y2, x3, y3)
			case 'Z':
				z.ClosePath()
			}
		}
		mask := image.NewAlpha(image.Rect(0, 0, w, h))
		z.Draw(mask, mask.Bounds(), image.Opaque, image.Point{})
		for i, a := range mask.Pix {
			l := uint8((int(a)*(pngLevels-1) + 127) / 255) //nolint:gosec // at most pngLevels-1
			if l > img.Pix[i/w*img.Stride+i%w] {
				img.Pix[i/w*img.Stride+i%w] = l
			}
		}
	}
	var out image.Image = img
	if c.image != nil {
		rgba := image.NewRGBA(img.Bounds())
		draw.Draw(rgba, rgba.Bounds(), img, image.Point{}, draw.Src)
		box := c.imageBox
		r := image.Rect(int(math.Round(box[0]*px)), int(math.Round(box[1]*px)),
			int(math.Round((box[0]+box[2])*px)), int(math.Round((box[1]+box[3])*px)))
		xdraw.CatmullRom.Scale(rgba, r, c.image.Image, c.image.Image.Bounds(), draw.Over, nil)
		out = rgba
	}
	var buf bytes.Buffer
	enc := png.Encoder{CompressionLevel: png.BestSpeed}
	if err := enc.Encode(&buf, out); err != nil {
		panic(err)
	}
	return buf.Bytes()
}

func LinearCanvas(l *Linear, h int, hrt bool) *canvas {
	c := &canvas{}
	B := float64(l.Bearer)
	x0 := B + float64(l.Quiet[0])
	n := len(l.Bars)
	c.w = x0 + float64(n+l.Quiet[1]) + B
	H := float64(h)
	hrt = hrt && l.Text != ""
	em := 0.0
	if hrt {
		if len(l.Digits) > 0 {
			em = 9
		} else {
			em = math.Min(10, float64(n)/(monoAdvance*float64(len([]rune(l.Text)))))
		}
	}
	ch := capHeight(em)
	long := 0.0
	addTop := 0.0
	if hrt && len(l.Digits) > 0 {
		long = 5
		if l.AddOn > 0 {
			addTop = ch + 1
		}
	}
	for i := 0; i < n; {
		if l.Bars[i] == 0 {
			i++
			continue
		}
		j := i
		isLong := l.Long != nil && l.Long[i]
		for j < n && l.Bars[j] == 1 && (l.Long == nil || l.Long[j] == isLong) {
			j++
		}
		top, bottom := B, B+H
		if isLong {
			bottom += long
		}
		if l.AddOn > 0 && i >= l.AddOn {
			top, bottom = B+addTop, B+H+long
		}
		c.rect(x0+float64(i), top, float64(j-i), bottom-top)
		i = j
	}
	c.h = B + H + B
	if B > 0 {
		c.rect(0, 0, c.w, B)
		c.rect(0, B+H, c.w, B)
		c.rect(0, B, B, H)
		c.rect(c.w-B, B, B, H)
	}
	if hrt {
		base := c.h + 1 + ch
		if len(l.Digits) == 0 {
			c.text(l.Text, x0+float64(n)/2, base, em)
		}
		for _, d := range l.Digits {
			if d.top {
				c.text(d.s, x0+d.x, B+ch, em)
			} else {
				c.text(d.s, x0+d.x, base, em)
			}
		}
		c.h = base + 1
	}
	return c
}
