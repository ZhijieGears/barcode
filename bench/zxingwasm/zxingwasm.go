// Package zxingwasm runs the zxing-cpp 3.2.1 readers built for WebAssembly by build.sh (wasi-sdk 34) in wazero
// v1.12.0 (https://github.com/tetratelabs/wazero/tree/v1.12.0), which runs C++ exceptions with its experimental
// exception handling.
package zxingwasm

import (
	"context"
	_ "embed"
	"encoding/binary"
	"errors"
	"sync"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"
	"github.com/tetratelabs/wazero/experimental"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
)

//go:embed zxing.wasm
var wasm []byte

type Point struct{ X, Y int }

type Result struct {
	Format, Text string
	Position     [4]Point
}

type reader struct {
	mu                  sync.Mutex
	mod                 api.Module
	alloc, free, read   api.Function
	in, out             uint32
	inCap, outCap       uint32
	stack               []uint64
}

var load = sync.OnceValues(func() (*reader, error) {
	ctx := context.Background()
	rt := wazero.NewRuntimeWithConfig(ctx, wazero.NewRuntimeConfig().
		WithCoreFeatures(api.CoreFeaturesV2|experimental.CoreFeaturesExceptionHandling))
	wasi_snapshot_preview1.MustInstantiate(ctx, rt)
	mod, err := rt.InstantiateWithConfig(ctx, wasm, wazero.NewModuleConfig().WithStartFunctions("_initialize"))
	if err != nil {
		return nil, err
	}
	r := &reader{
		mod: mod, alloc: mod.ExportedFunction("zx_alloc"), free: mod.ExportedFunction("zx_free"),
		read: mod.ExportedFunction("zx_read"), stack: make([]uint64, 5),
	}
	if r.alloc == nil || r.free == nil || r.read == nil {
		return nil, errors.New("zxing.wasm lacks zx_alloc, zx_free or zx_read")
	}
	return r, nil
})

// Load compiles and instantiates the module; Read calls it on first use.
func Load() error {
	_, err := load()
	return err
}

func (r *reader) buffer(ptr, capacity *uint32, size uint32) error {
	if *capacity >= size {
		return nil
	}
	ctx := context.Background()
	if *ptr != 0 {
		if _, err := r.free.Call(ctx, uint64(*ptr)); err != nil {
			return err
		}
	}
	res, err := r.alloc.Call(ctx, uint64(size))
	if err != nil {
		return err
	}
	if res[0] == 0 {
		return errors.New("zxing.wasm is out of memory")
	}
	*ptr, *capacity = uint32(res[0]), size
	return nil
}

// Read finds the symbols in a grey image of one byte per pixel, as zxingcpp.Read does.
func Read(gray []byte, width, height int) ([]Result, error) {
	r, err := load()
	if err != nil {
		return nil, err
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if err := r.buffer(&r.in, &r.inCap, uint32(len(gray))); err != nil { //nolint:gosec // an image fits in 4 GiB
		return nil, err
	}
	if err := r.buffer(&r.out, &r.outCap, 1<<16); err != nil {
		return nil, err
	}
	mem := r.mod.Memory()
	if !mem.Write(r.in, gray) {
		return nil, errors.New("image outside the module's memory")
	}
	for {
		s := r.stack
		s[0], s[1], s[2], s[3], s[4] = uint64(r.in), uint64(width), uint64(height), uint64(r.out), uint64(r.outCap) //nolint:gosec // sizes
		if err := r.read.CallWithStack(context.Background(), s); err != nil {
			return nil, err
		}
		n := int32(uint32(s[0])) //nolint:gosec // the function's i32 result
		if n < 0 {
			if err := r.buffer(&r.out, &r.outCap, uint32(-n)); err != nil {
				return nil, err
			}
			continue
		}
		b, ok := mem.Read(r.out, uint32(n))
		if !ok {
			return nil, errors.New("result outside the module's memory")
		}
		return parse(b), nil
	}
}

func parse(b []byte) []Result {
	u32 := func() uint32 {
		v := binary.LittleEndian.Uint32(b)
		b = b[4:]
		return v
	}
	str := func() string {
		n := u32()
		s := string(b[:n])
		b = b[n:]
		return s
	}
	out := make([]Result, u32())
	for i := range out {
		out[i].Format, out[i].Text = str(), str()
		for k := range 4 {
			out[i].Position[k] = Point{int(int32(u32())), int(int32(u32()))} //nolint:gosec // i32 coordinates
		}
	}
	return out
}
