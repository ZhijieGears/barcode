// The C interface the zxing-cpp 3.2.1 readers (bench/zxingcpp) export when built for WebAssembly by build.sh.
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string>

#include "ReadBarcode.h"

namespace {

void put32(uint8_t*& p, uint32_t v) {
	std::memcpy(p, &v, 4);
	p += 4;
}

} // namespace

extern "C" {

__attribute__((export_name("zx_alloc"))) uint8_t* zx_alloc(uint32_t size) {
	return static_cast<uint8_t*>(std::malloc(size));
}

__attribute__((export_name("zx_free"))) void zx_free(uint8_t* p) {
	std::free(p);
}

// zx_read reads the symbols in a grey image of one byte per pixel and writes their count, then for each its format
// and text (each a u32 length and the bytes) and the four corners (eight i32), little-endian, to out. It gives the
// bytes written, or minus the bytes needed when cap is too small.
__attribute__((export_name("zx_read"))) int32_t zx_read(const uint8_t* gray, int32_t width, int32_t height,
	uint8_t* out, int32_t cap) {
	ZXing::ImageView iv(gray, width, height, ZXing::ImageFormat::Lum);
	ZXing::ReaderOptions opts;
	opts.setTextMode(ZXing::TextMode::Plain);
	auto barcodes = ZXing::ReadBarcodes(iv, opts);
	size_t need = 4;
	for (auto& b : barcodes)
		need += 8 + ZXing::ToString(b.format()).size() + b.text().size() + 32;
	if (need > static_cast<size_t>(cap))
		return -static_cast<int32_t>(need);
	uint8_t* p = out;
	put32(p, static_cast<uint32_t>(barcodes.size()));
	for (auto& b : barcodes) {
		std::string f = ZXing::ToString(b.format());
		std::string t = b.text();
		put32(p, f.size());
		std::memcpy(p, f.data(), f.size());
		p += f.size();
		put32(p, t.size());
		std::memcpy(p, t.data(), t.size());
		p += t.size();
		auto pos = b.position();
		for (int i = 0; i < 4; i++) {
			put32(p, static_cast<uint32_t>(pos[i].x));
			put32(p, static_cast<uint32_t>(pos[i].y));
		}
	}
	return static_cast<int32_t>(p - out);
}

} // extern "C"
