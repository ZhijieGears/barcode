package measure

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime"

	"github.com/ZhijieGears/devkit/go/bench"

	_ "github.com/ZhijieGears/barcode/gen"
)

type Value struct {
	Symbology, Value string
}

func values(file string) []Value {
	b, err := os.ReadFile(filepath.Join("..", "tests", "cases", file))
	if err != nil {
		panic(err)
	}
	var f struct {
		Cases []struct {
			Params struct {
				Symbology string `json:"symbology"`
			} `json:"params"`
			Value string `json:"value"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(b, &f); err != nil {
		panic(err)
	}
	out := make([]Value, len(f.Cases))
	for i, c := range f.Cases {
		out[i] = Value{c.Params.Symbology, c.Value}
	}
	return out
}

func Run(file string, encode func(Value)) {
	bench.Footprint(func() []Value { return values(file) }, encode)
}

func RunC(file string, encode func(Value)) {
	vs := values(file)
	for range 100 {
		for _, v := range vs {
			func() {
				defer func() { _ = recover() }()
				encode(v)
			}()
		}
	}
	vs = nil
	report()
	runtime.KeepAlive(encode)
}

func report() {
	runtime.GC()
	runtime.GC()
	var m runtime.MemStats
	runtime.ReadMemStats(&m)
	fmt.Printf("heap_bytes %d\n", m.HeapAlloc+cHeap())
}
