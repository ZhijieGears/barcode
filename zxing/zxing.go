// Package zxing runs zxing.wasm, the zxing-cpp readers built for WebAssembly by build.sh, in wazero v1.12.0
// (https://github.com/tetratelabs/wazero/tree/v1.12.0), which runs C++ exceptions with its experimental exception
// handling.
package zxing

import (
	"context"
	"encoding/binary"
	"errors"
	"fmt"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"
	"github.com/tetratelabs/wazero/experimental"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
)

type Point struct{ X, Y int }

type Symbol struct {
	// Format is the zxing-cpp BarcodeFormat enum name, Identifier the ISO/IEC 15424 symbology identifier.
	Format, Identifier, Text string
	Position                 [4]Point
}

type Reader struct {
	rt       wazero.Runtime
	compiled wazero.CompiledModule
	idle     chan *instance
	slots    chan struct{}
}

type instance struct {
	mod               api.Module
	alloc, free, read api.Function
	in, out           uint32
	inCap, outCap     uint32
	stack             []uint64
}

func New(wasm []byte, instances int) (*Reader, error) {
	if instances < 1 {
		return nil, fmt.Errorf("zxing: %d instances", instances)
	}
	ctx := context.Background()
	rt := wazero.NewRuntimeWithConfig(ctx, wazero.NewRuntimeConfig().
		WithCoreFeatures(api.CoreFeaturesV2|experimental.CoreFeaturesExceptionHandling))
	if _, err := wasi_snapshot_preview1.Instantiate(ctx, rt); err != nil {
		return nil, err
	}
	compiled, err := rt.CompileModule(ctx, wasm)
	if err != nil {
		return nil, err
	}
	return &Reader{rt: rt, compiled: compiled, idle: make(chan *instance, instances), slots: make(chan struct{}, instances)}, nil
}

func (r *Reader) newInstance() (*instance, error) {
	mod, err := r.rt.InstantiateModule(context.Background(), r.compiled,
		wazero.NewModuleConfig().WithName("").WithStartFunctions("_initialize"))
	if err != nil {
		return nil, err
	}
	in := &instance{
		mod: mod, alloc: mod.ExportedFunction("zx_alloc"), free: mod.ExportedFunction("zx_free"),
		read: mod.ExportedFunction("zx_read"), stack: make([]uint64, 7),
	}
	if in.alloc == nil || in.free == nil || in.read == nil {
		_ = mod.Close(context.Background())
		return nil, errors.New("zxing.wasm lacks zx_alloc, zx_free or zx_read")
	}
	return in, nil
}

func (r *Reader) get(ctx context.Context) (*instance, error) {
	select {
	case in := <-r.idle:
		return in, nil
	default:
	}
	select {
	case in := <-r.idle:
		return in, nil
	case r.slots <- struct{}{}:
		in, err := r.newInstance()
		if err != nil {
			<-r.slots
		}
		return in, err
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

func (r *Reader) Read(ctx context.Context, gray []byte, width, height int, formats string) ([]Symbol, error) {
	in, err := r.get(ctx)
	if err != nil {
		return nil, err
	}
	out, err := in.readImage(gray, width, height, formats)
	if err != nil {
		_ = in.mod.Close(context.Background())
		<-r.slots
		return nil, err
	}
	r.idle <- in
	return out, nil
}

func (in *instance) buffer(ptr, capacity *uint32, size uint32) error {
	if *capacity >= size {
		return nil
	}
	ctx := context.Background()
	if *ptr != 0 {
		if _, err := in.free.Call(ctx, uint64(*ptr)); err != nil {
			return err
		}
		*ptr, *capacity = 0, 0
	}
	res, err := in.alloc.Call(ctx, uint64(size))
	if err != nil {
		return err
	}
	if res[0] == 0 {
		return errors.New("zxing.wasm is out of memory")
	}
	*ptr, *capacity = uint32(res[0]), size //nolint:gosec // a wasm32 pointer
	return nil
}

func (in *instance) readImage(gray []byte, width, height int, formats string) ([]Symbol, error) {
	if width < 1 || height < 1 || width > 65535 || height > 65535 || len(gray) != width*height || len(gray)+len(formats) > 1<<30 {
		return nil, fmt.Errorf("zxing: %d bytes for %d by %d pixels", len(gray), width, height)
	}
	size, extra := uint32(len(gray)), uint32(len(formats)) //nolint:gosec // at most 1 GiB, checked above
	if err := in.buffer(&in.in, &in.inCap, size+extra); err != nil {
		return nil, err
	}
	if err := in.buffer(&in.out, &in.outCap, 1<<16); err != nil {
		return nil, err
	}
	mem := in.mod.Memory()
	if !mem.Write(in.in, gray) || !mem.WriteString(in.in+size, formats) {
		return nil, errors.New("image outside the module's memory")
	}
	for {
		s := in.stack
		s[0], s[1], s[2] = uint64(in.in), uint64(width), uint64(height)
		s[3], s[4] = uint64(in.in+size), uint64(extra)
		s[5], s[6] = uint64(in.out), uint64(in.outCap)
		if err := in.read.CallWithStack(context.Background(), s); err != nil {
			return nil, err
		}
		n := int32(uint32(s[0])) //nolint:gosec // zx_read returns an i32
		if n < 0 {
			if err := in.buffer(&in.out, &in.outCap, uint32(-n)); err != nil {
				return nil, err
			}
			continue
		}
		b, ok := mem.Read(in.out, uint32(n))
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
