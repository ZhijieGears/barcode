package ops

import (
	"bytes"
	"encoding/base64"
	"image"
	_ "image/jpeg"
	"image/png"
	"math"

	"github.com/ZhijieGears/barcode/gen"
)

type Logo struct {
	Image   image.Image
	PNG     []byte
	Percent int
}

type LogoPlace struct {
	R0, R1, C0, C1 int
	X, Y, W, H     float64
	Image          *Logo
}

// maxLogoPixels keeps a decoded logo within 16 MiB of RGBA.
const maxLogoPixels = 4 << 20

func DecodeLogo(b64 string, percent int) (*Logo, error) {
	raw, err := base64.StdEncoding.DecodeString(b64)
	if err != nil {
		return nil, &RequestError{Detail: "logo.image is not base64"}
	}
	cfg, _, err := image.DecodeConfig(bytes.NewReader(raw))
	if err != nil {
		return nil, &RequestError{Detail: "logo.image is not a PNG or JPEG image"}
	}
	if cfg.Width == 0 || cfg.Height == 0 || cfg.Width*cfg.Height > maxLogoPixels {
		return nil, &RequestError{Detail: "logo.image has no pixels or more than 4 Mi pixels"}
	}
	img, _, err := image.Decode(bytes.NewReader(raw))
	if err != nil {
		return nil, &RequestError{Detail: "logo.image cannot be decoded: " + err.Error()}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		return nil, err
	}
	return &Logo{Image: img, PNG: buf.Bytes(), Percent: percent}, nil
}

// PlaceLogo puts the logo in the middle with a pad of one module and checks that it covers no function pattern but
// alignment patterns and leaves every error correction block at least half of its correction capacity.
func PlaceLogo(m *Matrix, l *Logo) (*LogoPlace, gen.ValueProblem) {
	b := l.Image.Bounds()
	w := float64(m.Cols) * float64(l.Percent) / 100
	h := w * float64(b.Dy()) / float64(b.Dx())
	p := &LogoPlace{X: (float64(m.Cols) - w) / 2, Y: (float64(m.Rows) - h) / 2, W: w, H: h, Image: l}
	p.R0, p.R1 = int(math.Floor(p.Y))-1, int(math.Ceil(p.Y+h))+1
	p.C0, p.C1 = int(math.Floor(p.X))-1, int(math.Ceil(p.X+w))+1
	if p.R0 < 0 || p.C0 < 0 || p.R1 > m.Rows || p.C1 > m.Cols || m.Budget == nil {
		return nil, ProblemLogo
	}
	damaged := map[int32]bool{}
	for r := p.R0; r < p.R1; r++ {
		for c := p.C0; c < p.C1; c++ {
			i := r*m.Cols + c
			if m.Func[i] && !m.Coverable[i] {
				return nil, ProblemLogo
			}
			if m.Owner[i] >= 0 {
				damaged[m.Owner[i]] = true
			}
		}
	}
	per := make([]int, len(m.Budget))
	for cw := range damaged {
		per[m.BlockOf[cw]]++
	}
	for k, n := range per {
		if n > m.Budget[k]/2 {
			return nil, ProblemLogo
		}
	}
	return p, ""
}
