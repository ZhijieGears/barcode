use rxing::{BarcodeFormat, EncodeHints, MultiFormatWriter, Writer};

pub const LIB_QRCODE: u32 = 0;
pub const LIB_FAST_QR: u32 = 1;
pub const LIB_RXING: u32 = 2;
pub const LIB_DATAMATRIX: u32 = 3;

pub const SYM_QR: u32 = 0;
pub const SYM_DATAMATRIX: u32 = 1;
pub const SYM_PDF417: u32 = 2;
pub const SYM_AZTEC: u32 = 3;

pub const FLAG_GS1: u32 = 1;
pub const FLAG_UTF8: u32 = 2;

struct Grid {
    width: usize,
    height: usize,
    dark: Vec<bool>,
}

fn qr_level(ecc: i32) -> usize {
    ecc.clamp(0, 3) as usize
}

fn encode(lib: u32, sym: u32, ecc: i32, flags: u32, data: &[u8]) -> Option<Grid> {
    let gs1 = flags & FLAG_GS1 != 0;
    match (lib, sym) {
        (LIB_QRCODE, SYM_QR) if !gs1 => {
            let level = [qrcode::EcLevel::L, qrcode::EcLevel::M, qrcode::EcLevel::Q, qrcode::EcLevel::H][qr_level(ecc)];
            let code = qrcode::QrCode::with_error_correction_level(data, level).ok()?;
            let n = code.width();
            let dark = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
            Some(Grid { width: n, height: n, dark })
        }
        (LIB_FAST_QR, SYM_QR) if !gs1 => {
            let level = [fast_qr::ECL::L, fast_qr::ECL::M, fast_qr::ECL::Q, fast_qr::ECL::H][qr_level(ecc)];
            let code = fast_qr::QRBuilder::new(data.to_vec()).ecl(level).build().ok()?;
            let n = code.size;
            let dark = code.data[..n * n].iter().map(|m| m.value()).collect();
            Some(Grid { width: n, height: n, dark })
        }
        (LIB_DATAMATRIX, SYM_DATAMATRIX) => {
            let list = datamatrix::SymbolList::default();
            let code = if gs1 {
                datamatrix::DataMatrix::encode_gs1(data, list).ok()?
            } else {
                datamatrix::DataMatrix::encode_str(std::str::from_utf8(data).ok()?, list).ok()?
            };
            let bm = code.bitmap();
            Some(Grid { width: bm.width(), height: bm.height(), dark: bm.bits().to_vec() })
        }
        (LIB_RXING, _) => {
            let text = std::str::from_utf8(data).ok()?;
            let mut hints = EncodeHints { Margin: Some("0".to_owned()), ..Default::default() };
            if gs1 {
                hints.Gs1Format = Some(true);
            } else if flags & FLAG_UTF8 != 0 {
                hints.CharacterSet = Some("UTF-8".to_owned());
            }
            let format = match sym {
                SYM_QR => {
                    hints.ErrorCorrection = Some(["L", "M", "Q", "H"][qr_level(ecc)].to_owned());
                    BarcodeFormat::QR_CODE
                }
                SYM_DATAMATRIX => BarcodeFormat::DATA_MATRIX,
                SYM_PDF417 => {
                    hints.ErrorCorrection = Some(ecc.to_string());
                    BarcodeFormat::PDF_417
                }
                SYM_AZTEC => {
                    hints.ErrorCorrection = Some(ecc.to_string());
                    BarcodeFormat::AZTEC
                }
                _ => return None,
            };
            let m = MultiFormatWriter.encode_with_hints(text, &format, 0, 0, &hints).ok()?;
            let (w, h) = (m.width() as usize, m.height() as usize);
            let mut dark = Vec::with_capacity(w * h);
            for y in 0..h {
                for x in 0..w {
                    dark.push(m.get(x as u32, y as u32));
                }
            }
            Some(Grid { width: w, height: h, dark })
        }
        _ => None,
    }
}

fn encode_into(lib: u32, sym: u32, ecc: i32, flags: u32, data: &[u8], out: &mut [u8]) -> i32 {
    let Some(g) = encode(lib, sym, ecc, flags, data) else {
        return -1;
    };
    let size = 8 + g.width * g.height;
    if size > out.len() {
        return -1;
    }
    out[..4].copy_from_slice(&(g.width as u32).to_le_bytes());
    out[4..8].copy_from_slice(&(g.height as u32).to_le_bytes());
    for (o, &d) in out[8..size].iter_mut().zip(&g.dark) {
        *o = d as u8;
    }
    size as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn barcode_encode(
    lib: u32,
    sym: u32,
    ecc: i32,
    flags: u32,
    data: *const u8,
    len: u32,
    out: *mut u8,
    cap: u32,
) -> i32 {
    let data = if len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(data, len as usize) } };
    let out = unsafe { std::slice::from_raw_parts_mut(out, cap as usize) };
    encode_into(lib, sym, ecc, flags, data, out)
}

fn read_into(gray: &[u8], width: u32, height: u32, out: &mut [u8]) -> i32 {
    let found = rxing::helpers::detect_multiple_in_luma(gray.to_vec(), width, height).unwrap_or_default();
    let found: Vec<(String, String)> =
        found.iter().map(|r| (r.getBarcodeFormat().to_string(), r.getText().to_owned())).collect();
    let need = 4 + found.iter().map(|(f, t)| 8 + f.len() + t.len()).sum::<usize>();
    if need > out.len() {
        return -(need as i32);
    }
    let mut p = 0;
    let mut put = |b: &[u8]| {
        out[p..p + b.len()].copy_from_slice(b);
        p += b.len();
    };
    put(&(found.len() as u32).to_le_bytes());
    for (f, t) in &found {
        put(&(f.len() as u32).to_le_bytes());
        put(f.as_bytes());
        put(&(t.len() as u32).to_le_bytes());
        put(t.as_bytes());
    }
    need as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn barcode_read(gray: *const u8, width: u32, height: u32, out: *mut u8, cap: u32) -> i32 {
    let gray = unsafe { std::slice::from_raw_parts(gray, (width * height) as usize) };
    let out = unsafe { std::slice::from_raw_parts_mut(out, cap as usize) };
    read_into(gray, width, height, out)
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(p: *mut u8, size: u32) {
    drop(unsafe { Vec::from_raw_parts(p, size as usize, size as usize) });
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn alloc(size: u32) -> *mut u8 {
    let mut v = vec![0u8; size as usize];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}
