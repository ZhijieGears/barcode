#!/usr/bin/env bash
# build.sh ZXING_CPP_TARBALL WASI_SDK_TARBALL OUT builds zxing.wasm, the reader of the read operation, to OUT: the
# zxing-cpp 3.2.1 sources in files.txt with Version.h (core/Version.h.in configured for the readers) and glue.cpp,
# compiled by wasi-sdk 34. data/build runs it with the archives its recipe pins by sha256 and checks the result.
# C++ exceptions use the exnref form of the WebAssembly exception handling proposal, which wazero v1.12 runs.
set -euo pipefail
[[ $# -eq 3 ]] || { echo "usage: build.sh ZXING_CPP_TARBALL WASI_SDK_TARBALL OUT" >&2; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/zxingwasm.XXXXXX")"
trap 'rm -rf "$work"' EXIT

mkdir "$work/sdk" "$work/include" "$work/obj"
tar -xzf "$2" -C "$work/sdk" --strip-components=1
sdk="$work/sdk"
tar -xzf "$1" -C "$work" zxing-cpp-3.2.1/core/src
src="$work/zxing-cpp-3.2.1/core/src"
cp "$here/Version.h" "$work/include/Version.h"

flags=(--target=wasm32-wasip1 --sysroot="$sdk/share/wasi-sysroot" -O2 -msimd128 -fwasm-exceptions
	-mllvm -wasm-use-legacy-eh=false -DZXING_INTERNAL -DZXING_READERS -I"$work/include" -I"$src" -w
	-ffile-prefix-map="$work"=zxing -ffile-prefix-map="$here"=zxing)
# wazero copies the wasm stack on entering every try_table, and clang puts one around each call that a throw may
# pass while destructors wait; that was 25,000 copies of 10 KiB per image. Only the decoders throw and catch, so
# only they and what they call inside their try blocks keep the cleanups; elsewhere -fignore-exceptions drops them.
eh='(^|/)(BitSource|CharacterSet|Content|ECI|GTIN|HRI|ReedSolomon|TextDecoder|Utf|ZXBigInteger|ODDataBarCommon|[A-Za-z]*Decoder)\.cpp$'
n=0
while read -r f; do
	n=$((n + 1))
	o="$work/obj/$(printf %04d $n).o"
	case "$f" in
	*.c) echo "$sdk/bin/clang ${flags[*]} -DZUECI_EMBED_NO_TO_ECI -c $src/$f -o $o" ;;
	*)
		mode=-fignore-exceptions
		[[ $f =~ $eh ]] && mode=
		echo "$sdk/bin/clang++ ${flags[*]} $mode -std=c++20 -c $src/$f -o $o"
		;;
	esac
done <"$here/files.txt" >"$work/commands"
echo "$sdk/bin/clang++ ${flags[*]} -fignore-exceptions -std=c++20 -c $here/glue.cpp -o $work/obj/9999.o" >>"$work/commands"
xargs -P "${JOBS:-$(nproc)}" -I{} sh -c '{}' <"$work/commands"
"$sdk/bin/clang++" "${flags[@]}" -mexec-model=reactor -L"$sdk/share/wasi-sysroot/lib/wasm32-wasip1/eh" \
	"$work"/obj/*.o -lunwind -o "$3"
