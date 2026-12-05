package compare

import (
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/ZhijieGears/devkit/go/bench"
)

func safe(f func() any) (out any) {
	defer func() {
		if recover() != nil {
			out = nil
		}
	}()
	return f()
}

func TestCorrectness(t *testing.T) {
	for _, p := range Parts {
		inputs := p.Inputs()
		for _, c := range p.Candidates {
			var wrong []string
			for _, in := range inputs {
				modules := c.Modules(safe(c.Prepare(in)))
				if got := decode(in, modules); got != in.Want {
					wrong = append(wrong, fmt.Sprintf("%s %q: %q, want %q", in.Symbology, in.Value, got, in.Want))
				}
			}
			t.Logf("CASES\t%s\t%s\t%d/%d\twrong %q", p.Name, c.Name, len(inputs)-len(wrong), len(inputs), first(wrong, 12))
			if c.Name == Own && len(wrong) > 0 {
				t.Errorf("%s: own code is wrong on %d inputs", p.Name, len(wrong))
			}
		}
	}
}

func decode(in Input, modules string) string {
	switch {
	case in.Image != nil && in.Partial:
		got := strings.Split(modules, "\x00")
		for _, w := range strings.Split(in.Want, "\x00") {
			i := slices.Index(got, w)
			if i < 0 {
				return modules
			}
			got = slices.Delete(got, i, i+1)
		}
		return in.Want
	case in.Image != nil:
		return modules
	case in.Symbology == "hanxin":
		if modules != "" && modules == zintMatrixCandidate.Modules(safe(zintMatrix(in))) {
			return in.Want
		}
		return ""
	case in.ECC != "" || strings.Contains(modules, "\n"):
		return decodeMatrix(in.Symbology, modules)
	}
	return decodeLinear(in.Symbology, modules)
}

func first(s []string, n int) []string { return s[:min(n, len(s))] }

func BenchmarkEncode(b *testing.B) {
	var names []string
	for _, n := range strings.Split(os.Getenv("PARTS"), "\n") {
		if n != "" {
			names = append(names, n)
		}
	}
	parts, err := Find(names)
	if err != nil {
		b.Fatal(err)
	}
	for _, p := range parts {
		inputs := p.Inputs()
		b.Run(BenchPart(p.Name), func(b *testing.B) { benchPart(b, p, inputs) })
	}
}

func benchPart(b *testing.B, p Part, inputs []Input) {
	own := -1
	cands := make([]bench.Candidate, len(p.Candidates))
	for ci, c := range p.Candidates {
		if c.Name == Own {
			own = ci
		}
		cands[ci] = bench.Candidate{Calls: make([]func(), len(inputs)), Pass: make([]bool, len(inputs))}
		for i, in := range inputs {
			call := c.Prepare(in)
			cands[ci].Calls[i] = func() { call() }
			cands[ci].Pass[i] = decode(in, c.Modules(safe(call))) == in.Want
		}
	}
	bench.Part(b, own, cands)
}
