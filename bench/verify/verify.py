# Reads back the PNGs that verify/main.go wrote with zxing-cpp (https://github.com/zxing-cpp/zxing-cpp, its
# Python wheel) and prints every case whose decoded data differs. zxing-cpp has no Han Xin reader: hanxin cases are
# compared module by module with Zint (https://github.com/zint/zint, through its Python binding zint-bindings).
# Run with python -I verify.py DIR.
import json
import sys

import numpy
import zint
import zxingcpp
from PIL import Image

directory = sys.argv[1]
formats = {
    "qr": "QRCode", "gs1-qr": "QRCode", "datamatrix": "DataMatrix", "gs1-datamatrix": "DataMatrix",
    "pdf417": "PDF417", "aztec": "Aztec", "gs1-aztec": "Aztec",
    "code128": "Code128", "gs1-128": "Code128", "ean-13": "EAN13", "upc-a": "UPCA", "ean-8": "EAN8", "upc-e": "UPCE",
    "code39": "Code39", "code39-full-ascii": "Code39Ext", "itf": "ITF", "itf-14": "ITF",
}


def expected(symbology, data):
    if symbology == "upc-a":
        return "0" + data
    if symbology == "upc-e":
        main, _, add = data.partition("+")
        ns, digits = main[0], main[1:7]
        last = digits[5]
        if last in "012":
            upca = ns + digits[0:2] + last + "0000" + digits[2:5]
        elif last == "3":
            upca = ns + digits[0:3] + "00000" + digits[3:5]
        elif last == "4":
            upca = ns + digits[0:4] + "00000" + digits[4]
        else:
            upca = ns + digits[0:5] + "0000" + last
        return "0" + upca + main[7] + ("+" + add if add else "")
    return data


def matrix_ok(case, results):
    params, value = case["params"], case["value"]
    sym = params["symbology"]
    for r in results:
        if r.format.name != formats[sym]:
            continue
        if params.get("input") == "hex":
            if bytes(r.bytes).hex() == value.lower():
                return True
        elif sym.startswith("gs1-"):
            if r.symbology_identifier in ("]Q3", "]d2", "]z1") and r.text == gs1_element_string(value):
                return True
        elif r.text == value:
            return True
    return False


def gs1_element_string(value):
    # (AI)data pairs; GS after a value whose length the AI does not fix, as the case's data would give.
    fixed = {"00": 18, "01": 14, "02": 14, "03": 14, "04": 16, "11": 6, "12": 6, "13": 6, "14": 2, "15": 6, "16": 6,
             "17": 6, "18": 6, "19": 6, "20": 2, "31": 10, "32": 10, "33": 10, "34": 10, "35": 10, "36": 10, "41": 16}
    parts = []
    rest = value
    while rest:
        ai, _, rest = rest[1:].partition(")")
        end = rest.find("(")
        data, rest = (rest, "") if end < 0 else (rest[:end], rest[end:])
        parts.append((ai, data))
    out = ""
    for i, (ai, data) in enumerate(parts):
        out += ai + data
        if i < len(parts) - 1 and ai[:2] not in fixed:
            out += "\x1d"
    return out


def hanxin_ok(case):
    s = zint.Symbol()
    s.symbology = zint.Symbology.HANXIN
    s.option_1 = int(case["ecc"][1])
    s.option_2 = int(case["size"])
    s.option_3 = (case["mask"] + 1) << 8
    params, value = case["params"], case["value"]
    if "eci" in case:
        s.eci = case["eci"]
    if params.get("input") == "hex":
        data = bytes.fromhex(value)
    else:
        s.input_mode = zint.InputMode.UNICODE
        data = value.encode()
    s.encode(data)
    bits = numpy.unpackbits(numpy.asarray(s.encoded_data), axis=1, bitorder="little")
    rows = ["".join("1" if bits[r][k] else "0" for k in range(s.width)) for r in range(s.rows)]
    return rows == case["modules"]


wrong = 0
entries = json.load(open(f"{directory}/list.json"))
for e in entries:
    case = e["case"]
    sym = case["params"]["symbology"]
    if sym == "hanxin":
        if not hanxin_ok(case):
            wrong += 1
            print("WRONG", e["file"], sym, repr(case["value"]), "differs from Zint")
        continue
    img = Image.open(f"{directory}/{e['file']}").convert("L")
    results = zxingcpp.read_barcodes(img, text_mode=zxingcpp.TextMode.Plain,
                                     ean_add_on_symbol=zxingcpp.EanAddOnSymbol.Read)
    if e["operation"] == "encodeMatrix":
        if not matrix_ok(case, results):
            wrong += 1
            print("WRONG", e["file"], sym, repr(case["value"]), "got", [(r.format.name, r.text) for r in results])
        continue
    want = expected(sym, case["data"])
    got = []
    for r in results:
        if r.format.name != formats[sym] and not (sym in ("upc-a", "upc-e", "ean-13") and r.format.name in ("EAN13", "UPCA", "UPCE")):
            continue
        text = r.text
        if r.symbology_identifier == "]E3":
            main_len = len(want.partition("+")[0])
            text = text[:main_len] + "+" + text[main_len:]
        if sym == "gs1-128" and r.symbology_identifier != "]C1":
            text = "not GS1: " + text
        got.append(text)
    if want not in got:
        wrong += 1
        print("WRONG", e["file"], sym, repr(case["value"]), "want", repr(want), "got", got)
print(f"{len(entries) - wrong}/{len(entries)} read back as expected")
sys.exit(1 if wrong else 0)
