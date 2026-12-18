// Package zxing runs zxing.wasm, the zxing-cpp readers built for WebAssembly by build.sh, on gearkit's
// WebAssembly pool (wazero v1.12.0, https://github.com/tetratelabs/wazero/tree/v1.12.0), which runs C++ exceptions
// with wazero's experimental exception handling.
package zxing

import (
	"context"
	"encoding/binary"
	"errors"
	"fmt"

	"github.com/ZhijieGears/gearkit/go/wasmpool"
	"github.com/tetratelabs/wazero/api"
	"github.com/tetratelabs/wazero/experimental"
)

type Point struct{ X, Y int }

type Symbol struct {
	// Format is the zxing-cpp BarcodeFormat enum name, Identifier the ISO/IEC 15424 symbology identifier.
	Format, Identifier, Text string
	Position                 [4]Point
}

type Reader struct {
	pool *wasmpool.Pool
}

type state struct {
	alloc, free, read api.Function
	in, out           uint32
	inCap, outCap     uint32
	stack             []uint64
}

func New(wasm []byte, instances int) (*Reader, error) {
	pool, err := wasmpool.New(wasm, wasmpool.Config{
		Name:      "zxing.wasm",
		Exports:   []string{"zx_alloc", "zx_free", "zx_read"},
		Instances: instances,
		Features:  experimental.CoreFeaturesExceptionHandling,
		Init: func(_ context.Context, in *wasmpool.Instance) error {
			in.State = &state{
				alloc: in.Func("zx_alloc"), free: in.Func("zx_free"), read: in.Func("zx_read"),
				stack: make([]uint64, 7),
			}
			return nil
		},
	})
	if err != nil {
		return nil, err
	}
	return &Reader{pool: pool}, nil
}

func (r *Reader) Close(ctx context.Context) error { return r.pool.Close(ctx) }

// Read returns ctx's error as soon as ctx ends; a zx_read already running then finishes in the background on its
// instance, which is closed afterwards (README of gearkit/go v0.9.0, section WebAssembly). The callback therefore
// writes only out, which is read only when With returned nil, and the instance's State.
func (r *Reader) Read(ctx context.Context, gray []byte, width, height int, formats string) ([]Symbol, error) {
	if width < 1 || height < 1 || width > 65535 || height > 65535 || len(gray) != width*height || len(gray)+len(formats) > 1<<30 {
		return nil, fmt.Errorf("zxing: %d bytes for %d by %d pixels", len(gray), width, height)
	}
	img := image{gray: gray, width: uint64(width), height: uint64(height), formats: formats}
	var out []Symbol
	err := r.pool.With(ctx, nil, func(in *wasmpool.Instance) error {
		st, ok := in.State.(*state)
		if !ok {
			return errors.New("zxing: an instance without its state")
		}
		var err error
		out, err = st.readImage(ctx, in.Mod.Memory(), img)
		return err
	})
	if err != nil {
		return nil, err
	}
	return out, nil
}

type image struct {
	gray          []byte
	width, height uint64
	formats       string
}

func (st *state) buffer(ctx context.Context, ptr, capacity *uint32, size uint32) error {
	if *capacity >= size {
		return nil
	}
	if *ptr != 0 {
		if _, err := st.free.Call(ctx, uint64(*ptr)); err != nil {
			return err
		}
		*ptr, *capacity = 0, 0
	}
	res, err := st.alloc.Call(ctx, uint64(size))
	if err != nil {
		return err
	}
	if res[0] == 0 {
		return errors.New("zxing.wasm is out of memory")
	}
	*ptr, *capacity = uint32(res[0]), size //nolint:gosec // a wasm32 pointer
	return nil
}

func (st *state) readImage(ctx context.Context, mem api.Memory, img image) ([]Symbol, error) {
	size, extra := uint32(len(img.gray)), uint32(len(img.formats)) //nolint:gosec // at most 1 GiB, checked by Read
	if err := st.buffer(ctx, &st.in, &st.inCap, size+extra); err != nil {
		return nil, err
	}
	if err := st.buffer(ctx, &st.out, &st.outCap, 1<<16); err != nil {
		return nil, err
	}
	if !mem.Write(st.in, img.gray) || !mem.WriteString(st.in+size, img.formats) {
		return nil, errors.New("image outside the module's memory")
	}
	for {
		s := st.stack
		s[0], s[1], s[2] = uint64(st.in), img.width, img.height
		s[3], s[4] = uint64(st.in+size), uint64(extra)
		s[5], s[6] = uint64(st.out), uint64(st.outCap)
		if err := st.read.CallWithStack(ctx, s); err != nil {
			return nil, err
		}
		n := int32(uint32(s[0])) //nolint:gosec // zx_read returns an i32
		if n < 0 {
			if err := st.buffer(ctx, &st.out, &st.outCap, uint32(-n)); err != nil {
				return nil, err
			}
			continue
		}
		b, ok := mem.Read(st.out, uint32(n))
		if !ok {
			return nil, errors.New("result outside the module's memory")
		}
		return parse(b), nil
	}
}

func parse(b []byte) []Symbol {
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
	out := make([]Symbol, u32())
	for i := range out {
		out[i].Format, out[i].Identifier, out[i].Text = str(), str(), str()
		for k := range 4 {
			out[i].Position[k] = Point{int(int32(u32())), int(int32(u32()))} //nolint:gosec // zx_read writes i32 coordinates
		}
	}
	return out
}
