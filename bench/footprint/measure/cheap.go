package measure

/*
// mallinfo2(3), glibc 2.33 and later (https://man7.org/linux/man-pages/man3/mallinfo.3.html): uordblks is the bytes allocated in the arenas, hblkhd the bytes in mmapped blocks.
#include <malloc.h>
static size_t c_heap(void) { struct mallinfo2 m = mallinfo2(); return m.uordblks + m.hblkhd; }
*/
import "C"

import (
	"fmt"
	"os"
	"runtime"
	"time"

	"github.com/ZhijieGears/barcode/bench/cases"
)

func cHeap() uint64 { return uint64(C.c_heap()) }

// RunC is Run for a candidate that allocates through C malloc (Zint, zxing-cpp through cgo): what the C heap grew by
// since the program started is added to the Go heap, with the passes of devkit v0.13.0 bench.Footprint (enough for
// about 1 s, 3 to 100).
func RunC(part string, prepare func(c map[string]any) any, run func(in any) any) {
	start := cHeap()
	src, err := cases.Of(part)
	var cs []map[string]any
	if err == nil {
		cs, _, err = src.Read(part, "..")
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	ins := make([]any, len(cs))
	for i, c := range cs {
		ins[i] = prepare(c)
	}
	cs = nil
	pass := func() {
		for _, in := range ins {
			func() {
				defer func() { _ = recover() }()
				run(in)
			}()
		}
	}
	t := time.Now()
	pass()
	passes := 100
	if d := time.Since(t); d > 0 {
		passes = int(min(max(int64(time.Second/d), 3), 100))
	}
	for range passes - 1 {
		pass()
	}
	ins = nil
	runtime.GC()
	runtime.GC()
	var m runtime.MemStats
	runtime.ReadMemStats(&m)
	fmt.Printf("heap_bytes %d\n", m.HeapAlloc+cHeap()-start)
	runtime.KeepAlive(run)
}
