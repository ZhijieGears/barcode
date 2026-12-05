package ops

import (
	"sync"
	"sync/atomic"
)

type Unit struct {
	Name string
	Load func()
}

func Units() []Unit {
	return []Unit{
		{"qr", func() { gfQR.get(); qrMasks.get() }},
		{"datamatrix", func() { gfDM.get() }},
		{"aztec", func() {
			gf16.get()
			gf64.get()
			gfDM.get()
			gf1024.get()
			gf4096.get()
		}},
		{"hanxin", func() { gfHanXin.get(); gf16.get(); hxMasks.get() }},
		{"font", func() { mono.get() }},
	}
}

type lazy[T any] struct {
	build func() T
	done  atomic.Bool
	mu    sync.Mutex
	v     T
}

func (l *lazy[T]) get() T {
	if l.done.Load() {
		return l.v
	}
	return l.slow()
}

func (l *lazy[T]) slow() T {
	l.mu.Lock()
	defer l.mu.Unlock()
	if !l.done.Load() {
		l.v = l.build()
		l.done.Store(true)
	}
	return l.v
}
