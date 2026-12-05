package rustcall

/*
// The C interface of bench/lang/rust/src/lib.rs, a static library built by build.sh with Rust 1.99.1.
#cgo LDFLAGS: ${SRCDIR}/libbarcode_rs.a -ldl -lm -lpthread
#include <stdint.h>
int32_t barcode_encode(uint32_t lib, uint32_t sym, int32_t ecc, uint32_t flags, const uint8_t *data, uint32_t len,
	uint8_t *out, uint32_t cap);
int32_t barcode_read(const uint8_t *gray, uint32_t width, uint32_t height, uint8_t *out, uint32_t cap);
*/
import "C"

import (
	"context"
	_ "embed"
	"encoding/binary"
	"sync"
	"unsafe"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
)

const (
	LibQRCode     = 0
	LibFastQR     = 1
	LibRxing      = 2
	LibDataMatrix = 3

	SymQR         = 0
	SymDataMatrix = 1
	SymPDF417     = 2
	SymAztec      = 3

	FlagGS1  = 1
	FlagUTF8 = 2
)

const outCap = 1 << 18

type Request struct {
	Lib, Sym uint32
	ECC      int32
	Flags    uint32
	Data     []byte
}

func Rows(out []byte) [][]byte {
	if len(out) < 8 {
		return nil
	}
	w, h := int(binary.LittleEndian.Uint32(out)), int(binary.LittleEndian.Uint32(out[4:]))
	rows := make([][]byte, h)
	for y := range rows {
		rows[y] = out[8+y*w : 8+(y+1)*w]
	}
	return rows
}

var buffers = sync.Pool{New: func() any { return new([outCap]byte) }}

func Cgo(r Request) []byte {
	buf, _ := buffers.Get().(*[outCap]byte)
	defer buffers.Put(buf)
	out := buf[:]
	var data *C.uint8_t
	if len(r.Data) > 0 {
		data = (*C.uint8_t)(unsafe.Pointer(&r.Data[0]))
	}
	n := C.barcode_encode(C.uint32_t(r.Lib), C.uint32_t(r.Sym), C.int32_t(r.ECC), C.uint32_t(r.Flags), data,
		C.uint32_t(len(r.Data)), (*C.uint8_t)(unsafe.Pointer(&out[0])), outCap)
	if n < 0 {
		return nil
	}
	return append([]byte(nil), out[:n]...)
}

type Found struct{ Format, Text string }

func parseFound(b []byte) []Found {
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
	out := make([]Found, u32())
	for i := range out {
		out[i].Format, out[i].Text = str(), str()
	}
	return out
}

func ReadCgo(gray []byte, width, height int) []Found {
	buf, _ := buffers.Get().(*[outCap]byte)
	defer buffers.Put(buf)
	n := C.barcode_read((*C.uint8_t)(unsafe.Pointer(&gray[0])), C.uint32_t(width), C.uint32_t(height),
		(*C.uint8_t)(unsafe.Pointer(&buf[0])), outCap)
	if n < 0 {
		return nil
	}
	return parseFound(buf[:n])
}

//go:embed barcode_rs.wasm
var module []byte

type Wasm struct {
	mod           api.Module
	encode, read  api.Function
	alloc, free   api.Function
	inPtr, outPtr uint32
	inCap         int
	stack         []uint64
}

func NewWasm(maxData int) (*Wasm, error) {
	ctx := context.Background()
	rt := wazero.NewRuntime(ctx)
	wasi_snapshot_preview1.MustInstantiate(ctx, rt)
	mod, err := rt.InstantiateWithConfig(ctx, module, wazero.NewModuleConfig().WithStartFunctions("_initialize"))
	if err != nil {
		return nil, err
	}
	w := &Wasm{
		mod: mod, encode: mod.ExportedFunction("barcode_encode"), read: mod.ExportedFunction("barcode_read"),
		alloc: mod.ExportedFunction("alloc"), free: mod.ExportedFunction("dealloc"), inCap: maxData,
		stack: make([]uint64, 8),
	}
	alloc := w.alloc
	for _, p := range []struct {
		ptr  *uint32
		size int
	}{{&w.inPtr, maxData}, {&w.outPtr, outCap}} {
		r, err := alloc.Call(ctx, uint64(p.size))
		if err != nil {
			return nil, err
		}
		*p.ptr = uint32(r[0])
	}
	return w, nil
}

func (w *Wasm) Encode(r Request) []byte {
	if len(r.Data) > w.inCap {
		return nil
	}
	mem := w.mod.Memory()
	mem.Write(w.inPtr, r.Data)
	s := w.stack
	s[0], s[1], s[2], s[3] = uint64(r.Lib), uint64(r.Sym), api.EncodeI32(r.ECC), uint64(r.Flags)
	s[4], s[5], s[6], s[7] = uint64(w.inPtr), uint64(len(r.Data)), uint64(w.outPtr), outCap
	if err := w.encode.CallWithStack(context.Background(), s); err != nil {
		return nil
	}
	n := int32(uint32(s[0]))
	if n < 0 {
		return nil
	}
	b, ok := mem.Read(w.outPtr, uint32(n))
	if !ok {
		return nil
	}
	return append([]byte(nil), b...)
}

func (w *Wasm) Read(gray []byte, width, height int) []Found {
	ctx := context.Background()
	if len(gray) > w.inCap {
		if _, err := w.free.Call(ctx, uint64(w.inPtr), uint64(w.inCap)); err != nil {
			return nil
		}
		r, err := w.alloc.Call(ctx, uint64(len(gray)))
		if err != nil {
			return nil
		}
		w.inPtr, w.inCap = uint32(r[0]), len(gray)
	}
	mem := w.mod.Memory()
	mem.Write(w.inPtr, gray)
	s := w.stack
	s[0], s[1], s[2], s[3], s[4] = uint64(w.inPtr), uint64(width), uint64(height), uint64(w.outPtr), outCap
	if err := w.read.CallWithStack(ctx, s); err != nil {
		return nil
	}
	n := int32(uint32(s[0]))
	if n < 0 {
		return nil
	}
	b, ok := mem.Read(w.outPtr, uint32(n))
	if !ok {
		return nil
	}
	return parseFound(b)
}
