package compare

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"strings"
	"syscall"
	"testing"
	"time"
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
		// A photograph may show symbols its expected text leaves out: what it names must be among what was read.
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

func cpuTime() time.Duration {
	var u syscall.Rusage
	_ = syscall.Getrusage(syscall.RUSAGE_SELF, &u)
	return time.Duration(u.Utime.Nano() + u.Stime.Nano())
}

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
	for ci, c := range p.Candidates {
		calls := make([]func() any, len(inputs))
		for i, in := range inputs {
			calls[i] = c.Prepare(in)
		}
		b.Run(fmt.Sprintf("c%d", ci), func(b *testing.B) {
			var m0, m1 runtime.MemStats
			runtime.GC()
			runtime.ReadMemStats(&m0)
			cpu0, wall0 := cpuTime(), time.Now()
			n := 0
			for b.Loop() {
				for _, call := range calls {
					safe(call)
				}
				n += len(calls)
			}
			wall, cpu := time.Since(wall0), cpuTime()-cpu0
			runtime.ReadMemStats(&m1)
			b.ReportMetric(0, "ns/op")
			b.ReportMetric(float64(wall.Nanoseconds())/float64(n), "ns/value")
			b.ReportMetric(float64(cpu.Nanoseconds())/float64(n), "cpu-ns/value")
			b.ReportMetric(float64(m1.TotalAlloc-m0.TotalAlloc)/float64(n), "B/value")
			b.ReportMetric(float64(m1.Mallocs-m0.Mallocs)/float64(n), "allocs/value")
		})
	}
}
