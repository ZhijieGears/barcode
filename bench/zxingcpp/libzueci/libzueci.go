//go:build native

// Package libzueci compiles libzueci as zxing-cpp 3.2.1 bundles it
// (https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/libzueci) through cgo; package zxingcpp links it.
package libzueci

/*
// libzueci, bundled with zxing-cpp 3.2.1, https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/libzueci
#cgo CFLAGS: -O2 -w -DZUECI_EMBED_NO_TO_ECI
*/
import "C"
