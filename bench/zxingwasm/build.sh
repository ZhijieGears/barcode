#!/usr/bin/env bash
# Builds zxing.wasm from the zxing-cpp 3.2.1 readers in ../zxingcpp and src/glue.cpp with wasi-sdk 34
# (https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-34); WASI_SDK is its directory. C++ exceptions use
# the exnref form of the WebAssembly exception handling proposal, which wazero v1.12 runs.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
src="$here/../zxingcpp"
sdk="${WASI_SDK:?set WASI_SDK to the wasi-sdk 34 directory}"
obj="$(mktemp -d "${TMPDIR:-/tmp}/zxingwasm.XXXXXX")"
trap 'rm -rf "$obj"' EXIT
flags=(--target=wasm32-wasip1 --sysroot="$sdk/share/wasi-sysroot" -O2 -msimd128 -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false
	-DZXING_INTERNAL -DZXING_READERS -I"$src" -w)
n=0
for f in $(cd "$src" && find . -name '*.cpp' ! -name ZXingC.cpp) "$here/src/glue.cpp"; do
	[[ $f = /* ]] || f="$src/$f"
	"$sdk/bin/clang++" "${flags[@]}" -std=c++20 -c "$f" -o "$obj/$n.o"
	n=$((n + 1))
done
"$sdk/bin/clang" "${flags[@]}" -DZUECI_EMBED_NO_TO_ECI -c "$src/libzueci/zueci.c" -o "$obj/zueci.o"
"$sdk/bin/clang++" "${flags[@]}" -mexec-model=reactor -L"$sdk/share/wasi-sysroot/lib/wasm32-wasip1/eh" \
	"$obj"/*.o -lunwind -o "$here/zxing.wasm"
