package barcode

import (
	"context"
	_ "embed"
	"encoding/base64"
	"errors"
	"net/http"
	"slices"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
)

//go:embed gear.yaml
var Manifest []byte

type Gear struct{}

var _ gen.Handler = (*Gear)(nil)

func New(c gearkit.Config) (*Gear, error) {
	units := gearkit.NewUnits(c)
	for _, u := range ops.Units() {
		gearkit.Unit(units, u.Name, func() (struct{}, error) {
			u.Load()
			return struct{}{}, nil
		})
	}
	if err := units.Start(); err != nil {
		return nil, err
	}
	return &Gear{}, nil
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
