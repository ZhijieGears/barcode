# barcode

生成条码：一维码（Code 128、GS1-128、EAN 与 UPC、Code 39、ITF）。每个操作收一批值（最多 100 个）与一组选项，按顺序给出每个值的结果：`valid`、发现的问题 `problems`、码的模块（`modules`，`1` 是深色），请求要时再给 SVG 与 PNG。值编不成码是正常的结果，不是错误；错误只用于整个请求无法处理的情况（颜色对比不够、选项不合法）。`problems` 的取值随码制增多，调用方遇到不认识的值，按“因别的原因编不成”处理。

- 契约：[`contract/openapi.yaml`](contract/openapi.yaml)；清单：[`gear.yaml`](gear.yaml)。
- 各语言的实现都要通过的用例：[`tests/cases/`](tests/cases/)。
- Go：`github.com/ZhijieGears/barcode`；`barcode.New()` 实现生成的 `gen.Handler`，launchpad 在进程内直接调，远程调用用 `gen.Client`，签名相同。
- 单独运行：`gear-barcode serve --socket PATH` 或 `--port N`；`/healthz`、`/manifest` 与 `Gear-Timeout` 头来自 [gearkit](https://github.com/ZhijieGears/gearkit)。

功能目录分给这个 Gear 的功能：

- 一维码生成：Code128、EAN-13、UPC、Code39、ITF
- 二维码生成：QR、DataMatrix、PDF417、Aztec、汉信码，带 Logo 与配色
- 从图片与扫描件里找出并识读多个码：模糊、倾斜、反光

每个功能做到了哪一步、依据哪些标准与法规、比过哪些候选、选了哪个：[`candidates.yaml`](candidates.yaml)。

## 图片

- 图片直接放在结果里：SVG 是文本，PNG 是 base64。一个码的图片通常只有几 KB，不经文件存储（launchpad 的 Gear 规范里只传引用的大文件指收进来的图片与 PDF）；一批最多 100 个值，单个结果最大的是长的 Code 128 在 40 像素一个模块时的 PNG，几十 KB。
- `render.module_px` 是一个模块的像素数（默认 4）；SVG 的 `viewBox` 以模块为单位，`width`、`height` 是同样的像素，缩放不失真。PNG 是调色板图：背景、前景与两者之间 14 级（给人读字符的抗锯齿用），条的边界都落在整像素上。
- 颜色是 `#RRGGBB`。背景必须比前景亮，按 WCAG 的相对亮度算的符号对比度至少 40%（ISO/IEC 15416 的 C 级），否则整个请求报 `gear.invalid_request`：反色与低对比的码很多扫描器读不了，宁可在生成时拦下。
- 人读字符用 Go Mono（Go 字体，BSD 许可，随 `golang.org/x/image` 带来），SVG 里是字形的轮廓，不依赖看图的机器装了什么字体。

## 一维码

`encodeLinear` 的 `symbology` 选码制，值的写法见契约。

- 空白区按各码制的标准：Code 128、Code 39、ITF 两边 10 个模块；EAN-13 左 11 右 7，EAN-8 两边 7，UPC-A 两边 9，UPC-E 左 9 右 7；带附加码时主码与附加码之间 9 个模块（GS1 要求 7 至 12），附加码右边 5 个。结果的 `quiet_zone` 给出两边的模块数，`modules` 不含空白区。
- Code 39 与 ITF 的宽元素是 3 个模块（标准允许窄元素的 2 至 3 倍）：整数个模块，像素对齐，3:1 是容差最大的一端。
- 条高默认：EAN-13、UPC-A、UPC-E 69 个模块，EAN-8 55 个（GS1 在 0.33 mm 模块下的 22.85 mm 与 18.23 mm）；别的取 50 与码宽 15% 中大的一个。人读字符在条下面，EAN 与 UPC 的守护条下伸 5 个模块、数字按标准的位置分组，附加码的数字在它上面。
- ITF-14 带 5 个模块宽的保护框（GS1 推荐 1.016 mm 模块下 4.8 mm）。
- Code 128 按位置与码集做动态规划，选出码字最少的 A、B、C 码集、切换与 SHIFT；U+0080 至 U+00FF 前加 FNC4（ISO/IEC 15417 的扩展字符）。
- GS1-128 收带括号的 AI 数据（GS1 数据的检查在 tagdata 这个 Gear），这里只查括号与 AI 的写法、预定长度的 AI（00、01、02、11 至 20、31 至 36、41 等）给的长度对不对——长度决定要不要 FNC1 分隔——字符是可见的 ASCII、数据不超过 48 个字符。人读字符是带括号的写法。
- 值里带了校验位就核对，不对报 `checksum`，不替它改；Code 39 的模 43 与 ITF 的模 10 校验位只在 `add_check` 时加。ITF 的位数是奇数时报 `length`，不在前面补 0（补了就改了数据）。

## 用例怎样核对

`tests/cases/` 里每个能编的用例，都用 Gear 自己画的 PNG 交给独立的读码器读回：`bench/verify`（在 `bench/` 下 `go run ./verify DIR` 写出 PNG 与清单，再用装了 zxing-cpp 与 Pillow 的 Python 在 `bench/verify/` 下 `python -I verify.py DIR`）。读回的数据与用例的 `data` 一致；用例文件的 `note` 写明读码器怎样表示 UPC、附加码与 GS1。

## 性能目标

## 候选与选择

用 devkit 的 `gearbench` 量（用法与 `bench/` 的约定见 devkit 的 README），原始输出在 `bench/results/`。比的是从值到模块的编码（不画图）；候选的对错用 gozxing 的读码器读出来比，它与 gozxing 的写码器不共用代码。Zint 2.16.0 的 C 源码原样放在 `bench/zint/`（BSD-3-Clause），经 cgo 调用，只在 `bench/` 里用。

## 版本

Go 1.27.4。

## 许可证

Apache-2.0。
