# Reads back the PNGs that verify/main.go wrote with zxing-cpp (https://github.com/zxing-cpp/zxing-cpp, its
# Python wheel) and prints every case whose decoded data differs. Run with python -I verify.py DIR.
import json
import sys

import zxingcpp
from PIL import Image

directory = sys.argv[1]
formats = {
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


wrong = 0
entries = json.load(open(f"{directory}/list.json"))
for e in entries:
    sym = e["params"]["symbology"]
    img = Image.open(f"{directory}/{e['file']}").convert("L")
    results = zxingcpp.read_barcodes(img, text_mode=zxingcpp.TextMode.Plain,
                                     ean_add_on_symbol=zxingcpp.EanAddOnSymbol.Read)
    want = expected(sym, e["data"])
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
        print("WRONG", e["file"], sym, repr(e["value"]), "want", repr(want), "got", got)
print(f"{len(entries) - wrong}/{len(entries)} read back as expected")
sys.exit(1 if wrong else 0)
