# barcode

生成条码：一维码（Code 128、GS1-128、EAN 与 UPC、Code 39、ITF）与二维码（QR、Data Matrix、PDF417、Aztec、汉信码，QR 可带 Logo）。每个操作收一批值（最多 100 个）与一组选项，按顺序给出每个值的结果：`valid`、发现的问题 `problems`、码的模块（`modules`，`1` 是深色），请求要时再给 SVG 与 PNG。值编不成码是正常的结果，不是错误；错误只用于整个请求无法处理的情况（颜色对比不够、选项不合法）。`problems` 的取值随码制增多，调用方遇到不认识的值，按“因别的原因编不成”处理。

- 契约：[`contract/openapi.yaml`](contract/openapi.yaml)；清单：[`gear.yaml`](gear.yaml)。
- 各语言的实现都要通过的用例：[`tests/cases/`](tests/cases/)。
- Go：`github.com/ZhijieGears/barcode`；`barcode.New(config)` 实现生成的 `gen.Handler`，launchpad 在进程内直接调，远程调用用 `gen.Client`，签名相同。
- 加载单位：`qr`、`datamatrix`、`aztec`、`hanxin` 各自的码表（有限域、掩模图形）与人读文字的字体 `font`；字符值表是编进二进制的静态数组（`ops/lookup_tables.go`，`ops/tables_test.go` 按标准的定义核对），不用加载，一维码与 PDF417 也没有要加载的。默认启动时全部加载；配置 `lazy`（`gear.yaml` 的 `config`，gearkit 的 `Config`，例如 `{"lazy":["aztec","hanxin"]}`）列出的单位第一次用到时才加载（launchpad 性能规范第 2 节），进程内经 `barcode.New(config)` 传入；单独运行时 gearkit v0.3.0 只把 `--config` 交给读数据包的 Gear，这个 Gear 不读数据包，所以照默认全部在启动时加载。测试在两种方式下各跑一遍。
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

## 二维码

`encodeMatrix` 的 `symbology` 选码制，选项与值的写法见契约。

- 字符集：值能全部用 ISO/IEC 8859-1 写时不写 ECI（各码制的默认字符集）；否则 QR、Data Matrix、PDF417、Aztec 写 UTF-8 与 ECI 26，汉信码写 GB 18030 与 ECI 32（ISO/IEC 20830 与 AIM ITS/04-023 要求写 ECI；Zint 2.16.0 也这样做），并用它的汉字模式。给了 `eci` 就按那个字符集写；`input: hex` 时值是原样的字节。
- 模式分段都按位置与状态做动态规划，取位数（码字）最少的；尺寸取装得下的最小的，`size` 可以指定；掩模按标准的罚分规则选，`mask` 可以指定；罚分在按行、按列打包成位的符号上用字运算算（`ops/board.go`），与逐个模块算的参照实现（`ops/board_test.go`）在随机符号上比对一致。纠错默认：QR M、汉信码 L2、PDF417 按数据码字数取 ISO/IEC 15438 附录 E 的推荐级、Aztec 23% 加 3 个码字。尺寸有余时不自动提高纠错等级：要多少给多少。
- 空白区（结果的 `quiet_zone`，四边相同）：QR 4、汉信码 3、PDF417 2、Data Matrix 1、Aztec 0（Aztec 不需要空白区），都是各自标准的最小值。
- PDF417 行高 3 个模块（标准的最小值），`modules` 里每行重复 3 次；列数默认取符号宽最接近高两倍的。
- Data Matrix 只做 ECC 200 的 24 种正方形与 6 种长方形尺寸（`shape: rectangle` 时只在长方形里选），不做 DMRE（ISO/IEC 21471）。EDIFACT 只在一组三个码字的末尾退出：zxing-cpp 按整组读 EDIFACT，组中间退出它读不出。数据正好填满符号时省去最后的退出码（标准允许）。
- Logo 只给 QR：画在中央，四周留 1 个模块宽的底色；Logo 遮住的模块按丢失算，只有不遮住定位、时序、格式与版本信息（校正图形可以遮，读码器缺一个校正图形照样能读），并且每个纠错块丢失的码字不超过它能纠正的一半时才接受，否则报 `logo`，留一半给印刷与扫描的损伤。默认宽度 15%：H 级下常见长度的网址在 15% 时都能放下，20% 在小版本上常常超出。Aztec 的中央是定位图形、PDF417 没有中央，都不收 Logo；Data Matrix 与汉信码试过：小尺寸时即使 10% 也超出纠错的一半，大尺寸时中央是校正图形，实际上放不下，所以也不收。有 Logo 时 PNG 是 RGBA（Logo 按 Catmull-Rom 缩放），SVG 里是 PNG 的 data URI。

## 用例怎样核对

`tests/cases/` 里每个能编的用例，都用 Gear 自己画的 PNG 交给独立的读码器读回：`bench/verify`（在 `bench/` 下 `go run ./verify DIR` 写出 PNG 与清单，再用装了 zxing-cpp、Pillow 与 zint-bindings 的 Python 在 `bench/verify/` 下 `python -I verify.py DIR`）。读回的数据与用例的 `data`（二维码是值）一致；用例文件的 `note` 写明读码器怎样表示 UPC、附加码与 GS1。

- 没有开源的汉信码读码器：汉信码的用例与 Zint 2.16.0（另一份独立的实现）在同一版本、纠错等级与掩模下逐个模块相同，自动选的版本与掩模也与 Zint 相同。
- 标准里印的码逐个模块核对（`ops/worked_test.go`，图由 Zint 的测试转录）：ISO/IEC 18004 图 1、图 29 与附录 I，ISO/IEC 16022 图 1、O.2、R.1，ISO/IEC 15438 图 1 与附录 Q，ISO/IEC 24778 图 1、G.2 与 I.1，ISO/IEC 20830 图 1 与附录 K 的 K.4、K.6、K.7、K.8，GS1 通用规范里的 GS1 QR 与 GS1 DataMatrix 各一个。

## 性能目标

## 候选与选择

用 devkit 的 `gearbench` 量（用法与 `bench/` 的约定见 devkit 的 README），原始输出在 `bench/results/`。比的是从值到模块的编码（不画图）；候选的对错用 gozxing 的读码器读出来比，它与 gozxing 的写码器不共用代码。PDF417 用 `bench/compare` 里的读码程序（gozxing 没有 PDF417 读码器），汉信码比与 Zint 的模块是否相同。二维码的输入只取除纠错等级外不设选项的用例，各候选都能照样写。Zint 2.16.0 的 C 源码原样放在 `bench/zint/`（BSD-3-Clause），经 cgo 调用，只在 `bench/` 里用。跑 bench 要 C 编译器。

Rust 的候选（这个 `try/rust` 分支）：`bench/lang/rust` 把 qrcode、fast_qr、datamatrix 与 rxing 的写码器、rxing 的读码器（`detect_multiple_in_luma`）包成一个 C 接口，`bench/rustcall` 经 cgo 链它的静态库、经 wazero 跑它编成的 WebAssembly，两种调用各是一个候选。跑 bench 之前先 `bench/rustcall/build.sh`（要 Rust 工具链与 `wasm32-wasip1` 目标：rxing 的读码结果取 `SystemTime::now()`，在 `wasm32-unknown-unknown` 上会 panic；wazero 给它 WASI）；静态库与 `.wasm` 不进 Git；这些候选同样在构建标签 `native` 后面。足迹（常驻内存）连 C 与 Rust 经 malloc 占的一起算（glibc 的 `mallinfo2`），所以 Zint 与 Rust cgo 候选的读数包括它们自己分配的内存。

读码（“从图片与扫描件里找出并识读多个码”）先比现成的读码器，Gear 还没有读码的操作。输入有两种：`bench/compare/readinputs.go` 合成的图（清晰、模糊、倾斜、反光、一图多码，各部分的做法写在 `candidates.yaml`），与 ZXing 的 blackbox 测试里的实拍照片（`bench/images/zxing/`，取自 zxing/zxing 的提交 c89b958f，Apache-2.0，许可与 NOTICE 一起放着，期望的文字原样保留）。zxing-cpp 3.2.1 的读码部分原样放在 `bench/zxingcpp/`（Apache-2.0，内含 BSD-3-Clause 的 libzueci）。同一份源码编成的 WebAssembly 由 wazero 在进程内运行：`bench/zxingwasm/build.sh` 取 wasi-sdk 34（没设 `WASI_SDK` 时下载发布的压缩包、按发布列出的 sha256 核对），编出 `zxing.wasm` 并按仓库里的 `zxing.wasm.sha256` 核对（`--update` 改写它）；`.wasm` 不进仓库，没有它 `bench/compare` 编译不过。经 cgo 调 zxing-cpp 的候选要 C++ 编译器，放在构建标签 `native` 后面：测量时 `GOFLAGS=-tags=native`，不带标签时 bench 照样能编译。读码的足迹是逐张读完全部实拍照片、释放图片之后读码器自己留着的内存。

## 版本

Go 1.27.4。

## 许可证

Apache-2.0。
