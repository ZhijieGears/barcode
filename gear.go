package barcode

import (
	"context"
	_ "embed"
	"encoding/base64"
	"errors"
	"net/http"
	"runtime"
	"slices"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
	"github.com/ZhijieGears/barcode/zxing"
)

//go:embed gear.yaml
var Manifest []byte

type Gear struct {
	reader func() (reader, error)
}

type reader struct {
	r       *zxing.Reader
	missing error
}

var _ gen.Handler = (*Gear)(nil)

func Open(dataDir string, c gearkit.Config) (http.Handler, error) {
	g, _, err := New(dataDir, c)
	if err != nil {
		return nil, err
	}
	return Handler(g)
}

// New builds the Gear on the data installed in dataDir. Everything it builds from code or data is a load unit
// registered in the returned Units (launchpad docs/platform/performance.md section 2): data packages, raw files
// and the models of c.Models through Units.Data, the rest through gearkit.Unit; nothing is built at package
// initialization.
func New(dataDir string, c gearkit.Config) (*Gear, *gearkit.Units, error) {
	units := gearkit.NewUnits(c)
	data, err := units.Data(dataDir, Manifest)
	if err != nil {
		return nil, nil, err
	}
	g := &Gear{reader: gearkit.Unit(units, "zxing", func() (reader, error) {
		b, err := data.File("zxing")
		if errors.Is(err, datapack.ErrMissing) {
			return reader{missing: err}, nil
		}
		if err != nil {
			return reader{}, err
		}
		r, err := zxing.New(b, runtime.GOMAXPROCS(0))
		return reader{r: r}, err
	})}
	for _, u := range ops.Units() {
		gearkit.Unit(units, u.Name, func() (struct{}, error) {
			u.Load()
			return struct{}{}, nil
		})
	}
	if err := units.Start(); err != nil {
		return nil, nil, err
	}
	return g, units, nil
}

func (g *Gear) Read(ctx context.Context, req *gen.ReadRequest) (*gen.ReadOK, error) {
	rd, err := g.reader()
	if err != nil {
		return nil, err
	}
	if rd.missing != nil {
		return nil, rd.missing
	}
	formats := ops.ReadFormats(req.Symbologies)
	out := make([]gen.ReadResult, len(req.Values))
	for i, v := range req.Values {
		img, p := ops.Grey(v)
		if p != "" {
			out[i] = ops.ReadProblem(p)
			continue
		}
		found, err := rd.r.Read(ctx, img.Pix, img.Rect.Dx(), img.Rect.Dy(), formats)
		if err != nil {
			return nil, err
		}
		out[i] = ops.ReadResult(found, req.Symbologies)
	}
	return &gen.ReadOK{Results: out}, nil
}

func (g *Gear) EncodeLinear(_ context.Context, req *gen.EncodeLinearRequest) (*gen.EncodeLinearOK, error) {
	style, formats, err := ops.StyleOf(req.Render)
	if err != nil {
		return nil, err
	}
	o := ops.LinearOptions{AddCheck: req.AddCheck.Or(false)}
	hrt := req.HumanReadable.Or(true)
	out := make([]gen.LinearResult, len(req.Values))
	for i, v := range req.Values {
		l, p := ops.EncodeLinear(req.Symbology, v, o)
		out[i] = ops.LinearResult(v, l, p)
		if p != "" || len(formats) == 0 {
			continue
		}
		h := req.Height.Or(ops.LinearHeight(l))
		c := ops.LinearCanvas(l, h, hrt)
		if slices.Contains(formats, gen.RenderFormatsItemSvg) {
			out[i].Svg = gen.NewOptString(c.SVG(style))
		}
		if slices.Contains(formats, gen.RenderFormatsItemPNG) {
			out[i].PNG = gen.NewOptString(base64.StdEncoding.EncodeToString(c.PNG(style)))
		}
	}
	return &gen.EncodeLinearOK{Results: out}, nil
}

func (g *Gear) EncodeMatrix(_ context.Context, req *gen.EncodeMatrixRequest) (*gen.EncodeMatrixOK, error) {
	style, formats, err := ops.StyleOf(req.Render)
	if err != nil {
		return nil, err
	}
	o, err := ops.MatrixOptionsOf(req)
	if err != nil {
		return nil, err
	}
	var logo *ops.Logo
	if req.Logo.Set {
		if logo, err = ops.DecodeLogo(req.Logo.Value.Image, req.Logo.Value.Size.Or(15)); err != nil {
			return nil, err
		}
	}
	out := make([]gen.MatrixResult, len(req.Values))
	for i, v := range req.Values {
		m, p := ops.EncodeMatrix(v, o)
		var place *ops.LogoPlace
		if p == "" && logo != nil {
			place, p = ops.PlaceLogo(m, logo)
		}
		out[i] = ops.MatrixResult(v, m, p)
		if p != "" || len(formats) == 0 {
			continue
		}
		c := ops.MatrixCanvas(m, place)
		if slices.Contains(formats, gen.RenderFormatsItemSvg) {
			out[i].Svg = gen.NewOptString(c.SVG(style))
		}
		if slices.Contains(formats, gen.RenderFormatsItemPNG) {
			out[i].PNG = gen.NewOptString(base64.StdEncoding.EncodeToString(c.PNG(style)))
		}
	}
	return &gen.EncodeMatrixOK{Results: out}, nil
}

func (g *Gear) NewError(ctx context.Context, err error) *gen.ProblemStatusCode {
	var p gearkit.Problem
	if re := (*ops.RequestError)(nil); errors.As(err, &re) {
		p = gearkit.Problem{Status: http.StatusBadRequest, Code: gearkit.CodeInvalidRequest, Detail: re.Detail}
	} else {
		p = gearkit.ProblemFor(ctx, err)
	}
	return &gen.ProblemStatusCode{StatusCode: p.Status, Response: gen.Problem{
		Type: "about:blank", Status: p.Status, Code: p.Code, Retryable: p.Retryable,
		Detail: gen.NewOptString(p.Detail),
	}}
}

func Handler(g *Gear) (http.Handler, error) {
	return gen.NewServer(g,
		gen.WithErrorHandler(gearkit.ErrorHandler),
		gen.WithNotFound(gearkit.NotFound),
		gen.WithMethodNotAllowed(gearkit.MethodNotAllowed),
	)
}
