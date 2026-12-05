package measure

/*
// mallinfo2(3), glibc 2.33 and later (https://man7.org/linux/man-pages/man3/mallinfo.3.html): uordblks is the bytes allocated in the arenas, hblkhd the bytes in mmapped blocks.
#include <malloc.h>
static size_t c_heap(void) { struct mallinfo2 m = mallinfo2(); return m.uordblks + m.hblkhd; }
*/
import "C"

func cHeap() uint64 { return uint64(C.c_heap()) }
