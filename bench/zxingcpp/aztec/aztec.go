//go:build native

// Package aztec compiles the aztec sources of zxing-cpp 3.2.1 (https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/aztec)
// through cgo; package zxingcpp links them.
package aztec

/*
// zxing-cpp 3.2.1 core, https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/aztec
#cgo CXXFLAGS: -std=c++20 -O2 -w -DZXING_INTERNAL -DZXING_C_API -I${SRCDIR}/..
*/
import "C"
