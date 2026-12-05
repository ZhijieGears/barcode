#!/usr/bin/env bash
# Builds zxing.wasm from the zxing-cpp 3.2.1 readers in ../zxingcpp and src/glue.cpp with wasi-sdk 34
# (https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-34), then checks it against zxing.wasm.sha256;
# --update rewrites that file instead. WASI_SDK may name an unpacked wasi-sdk 34; otherwise the release archive is
# downloaded once into the cache and checked against the sha256 digests the release lists. C++ exceptions use the
# exnref form of the WebAssembly exception handling proposal, which wazero v1.12 runs.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
src="$here/../zxingcpp"

if [[ -z "${WASI_SDK:-}" ]]; then
	case "$(uname -s)-$(uname -m)" in
	Linux-x86_64) asset=x86_64-linux sum=b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4 ;;
	Linux-aarch64) asset=arm64-linux sum=f7e243dff54d60bcc576e94d6166b69f410f2500ae4a9ceef34315be10e77971 ;;
	Darwin-x86_64) asset=x86_64-macos sum=87d27fa8adc68dee59bfbf2e22a6d34ef717c34d6bf1d8af2a56fc929d9ce0eb ;;
	Darwin-arm64) asset=arm64-macos sum=9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9 ;;
	*) echo "no wasi-sdk 34 release for $(uname -s) $(uname -m); set WASI_SDK" >&2; exit 1 ;;
	esac
	cache="${XDG_CACHE_HOME:-$HOME/.cache}/zxingwasm"
	WASI_SDK="$cache/wasi-sdk-34.0-$asset"
	if [[ ! -x "$WASI_SDK/bin/clang++" ]]; then
		mkdir -p "$cache"
		archive="$cache/wasi-sdk-34.0-$asset.tar.gz"
		curl -fsSL -o "$archive" "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/wasi-sdk-34.0-$asset.tar.gz"
		echo "$sum  $archive" | sha256sum -c --quiet -
		tar -xzf "$archive" -C "$cache"
		rm "$archive"
	fi
fi

obj="$(mktemp -d "${TMPDIR:-/tmp}/zxingwasm.XXXXXX")"
trap 'rm -rf "$obj"' EXIT
flags=(--target=wasm32-wasip1 --sysroot="$WASI_SDK/share/wasi-sysroot" -O2 -msimd128 -fwasm-exceptions
	-mllvm -wasm-use-legacy-eh=false -DZXING_INTERNAL -DZXING_READERS -I"$src" -w
	-ffile-prefix-map="$src"=zxingcpp -ffile-prefix-map="$here"=zxingwasm)
# wazero copies the wasm stack on entering every try_table, and clang puts one around each call that a throw may
# pass while destructors wait; that was 25,000 copies of 10 KiB per image. Only the decoders throw and catch, so
# only they and what they call inside their try blocks keep the cleanups; elsewhere -fignore-exceptions drops them.
eh='/(BitSource|CharacterSet|Content|ECI|GTIN|HRI|ReedSolomon|TextDecoder|Utf|ZXBigInteger|ODDataBarCommon|[A-Za-z]*Decoder)\.cpp$'
{ find "$src" -name '*.cpp' ! -name ZXingC.cpp | LC_ALL=C sort; echo "$here/src/glue.cpp"; } | awk '{printf "%04d %s\n", NR, $0}' |
	while read -r n f; do
		mode=-fignore-exceptions
		[[ $f =~ $eh ]] && mode=
		echo "$n $f $mode"
	done >"$obj/list"
while read -r n f mode; do
	echo "$WASI_SDK/bin/clang++ ${flags[*]} $mode -std=c++20 -c $f -o $obj/$n.o"
done <"$obj/list" | xargs -P "$(nproc)" -I{} sh -c '{}'
"$WASI_SDK/bin/clang" "${flags[@]}" -DZUECI_EMBED_NO_TO_ECI -c "$src/libzueci/zueci.c" -o "$obj/zueci.o"
"$WASI_SDK/bin/clang++" "${flags[@]}" -mexec-model=reactor -L"$WASI_SDK/share/wasi-sysroot/lib/wasm32-wasip1/eh" \
	"$obj"/*.o -lunwind -o "$obj/zxing.wasm"

if [[ "${1:-}" == --update ]]; then
	(cd "$obj" && sha256sum zxing.wasm) >"$here/zxing.wasm.sha256"
else
	(cd "$obj" && sha256sum -c --quiet "$here/zxing.wasm.sha256")
fi
cp "$obj/zxing.wasm" "$here/zxing.wasm"
