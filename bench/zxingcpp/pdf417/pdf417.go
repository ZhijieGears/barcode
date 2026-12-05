//go:build native

// Package pdf417 compiles the pdf417 sources of zxing-cpp 3.2.1 (https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/pdf417)
// through cgo; package zxingcpp links them.
package pdf417

/*
// zxing-cpp 3.2.1 core, https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/pdf417
#cgo CXXFLAGS: -std=c++20 -O2 -w -DZXING_INTERNAL -DZXING_C_API -I${SRCDIR}/..
*/
import "C"
