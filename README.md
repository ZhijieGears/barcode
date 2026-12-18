# barcode

生成条码：一维码（Code 128、GS1-128、EAN 与 UPC、Code 39、ITF）与二维码（QR、Data Matrix、PDF417、Aztec、汉信码，QR 可带 Logo）；从图片与扫描件里找出并识读码，一张图可以有好几个。每个操作收一批值与一组选项，按顺序给出每个值的结果：`valid` 与发现的问题 `problems`；生成给码的模块（`modules`，`1` 是深色），请求要时再给 SVG 与 PNG；读码给找到的码。值编不成码、读不成图是正常的结果，不是错误；错误只用于整个请求无法处理的情况（颜色对比不够、选项不合法、读码器没装）。`problems` 的取值随码制增多，调用方遇到不认识的值，按“因别的原因编不成或读不成”处理。

- 契约：[`contract/openapi.yaml`](contract/openapi.yaml)；清单：[`gear.yaml`](gear.yaml)。
- 各语言的实现都要通过的用例：[`tests/cases/`](tests/cases/)。
- Go：`github.com/ZhijieGears/barcode`；`barcode.New(数据目录, config)` 给出实现生成的 `gen.Handler` 的 Gear 与它的加载单位（数据目录里放清单列出的 `zxing.wasm`），`barcode.Open` 再包成 HTTP 处理器，launchpad 在进程内直接调，远程调用用 `gen.Client`，签名相同。
- 加载单位：`qr`、`datamatrix`、`aztec`、`hanxin` 各自的码表（有限域、掩模图形），人读文字的字体 `font`，读码器 `zxing`（编译 `zxing.wasm`）；字符值表是编进二进制的静态数组（`ops/lookup_tables.go`，`ops/tables_test.go` 按标准的定义核对），不用加载，一维码与 PDF417 也没有要加载的。默认启动时全部加载；配置 `lazy`（`gear.yaml` 的 `config`，gearkit 的 `Config`，例如 `{"lazy":["aztec","hanxin"]}`）列出的单位第一次用到时才加载（launchpad 性能规范第 2 节），进程内经 `barcode.New(数据目录, config)`、单独运行时经 `--config` 传入。全部用例在启动时加载的方式下跑；每个单位另有一个用例在全部懒加载时跑，并由几个请求同时第一次用到它（`gear_test.go` 的 `unitCase`，CI 开竞态检测）。
- 单独运行：`gear-barcode serve --data DIR --socket PATH` 或 `--port N`，`DIR` 里放 `zxing.wasm`（没有时读码返回 `gear.data_missing`，生成照常）；`/healthz`、`/manifest` 与 `Gear-Timeout` 头来自 [gearkit](https://github.com/ZhijieGears/gearkit)。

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

## 读码

`read` 的每个值是一张 base64 的 PNG 或 JPEG，结果给出图里找到的每个码：码制 `symbology`、ISO/IEC 15424 的码制标识 `identifier`、文字 `text` 与四个角的像素位置 `position`，按角的最上沿、再按最左排序。

- 读码器是 zxing-cpp 3.2.1，编成 WebAssembly 的数据文件 `zxing.wasm`，由 wazero 在进程内运行（比较与选择见下文的候选）。它不进 Git，照数据包发布（launchpad 的 Gear 规范 3.3 节）：配方在 `data/recipes.go`（`data/build` 与 `bench/load` 都用它），钉住 zxing-cpp 的发布包与各平台 wasi-sdk 34 的地址与 sha256，`data/zxing/build.sh` 编 `data/zxing/files.txt` 列出的源码（`data/zxing/Version.h` 是上游 `core/Version.h.in` 只开读码器时的配置结果）与 `data/zxing/glue.cpp`，结果要等于配方钉住的 sha256。本地 `go run ./data/build build zxing dist` 编出并放进 gearkit 的缓存，测试与 bench 从缓存取；`list` 把清单的 `data` 条目写好；发布打标签 `data/zxing/<zxing-cpp 的版本>`，CI 照同一个配方构建。
- C++ 的异常只在 zxing-cpp 真正抛出与捕获的源码里保留清理代码（`build.sh` 的注释写明哪些），其余用 `-fignore-exceptions` 编：wazero v1.12 每进入一个 `try_table` 都复制整个 wasm 栈，全部保留时每张图约 25,000 次、分配 273 MB；这样编之后约 2.7 MB，437 个读码输入上的结果与 cgo 编的 zxing-cpp 逐个相同。
- 加载单位 `zxing` 编译 `zxing.wasm`，约 0.26 s、堆多 6.6 MB（`bench/load`，读数在 `candidates.yaml` 的 `load`）；别的单位（qr、datamatrix、aztec、hanxin、font）各 5–180 µs、2–33 KB，启动时一起加载也无妨，值得懒加载的只有它。它经 gearkit 的 WebAssembly 池编译与运行（实例数取 `GOMAXPROCS`）：部署设了 `GEAR_WASM_CACHE`（一个只属于服务账号的目录）时，编出的机器码存在那里，重启后直接读、不再编译；读码到了请求的期限（`Gear-Timeout`）立即返回超时（`gear.timeout`），`zxing.wasm` 里已经在跑的那次调用在后台跑完，之后它的实例丢掉、名额让给下一次；超过期限 1 分钟还没跑完的在 `/healthz` 里记为卡住（gearkit 的 README，WebAssembly 一节）。在每个循环检查期限才能当场停下，实测让读码慢 5 倍（10 ms → 53 ms），所以不这样做。
- 实例池：编译一次，实例按需要建，最多 `GOMAXPROCS` 个，每个实例一次读一张图；每个实例约 1.3 MB 线性内存，读大图时随图增长、读完不缩。一次调用出错（陷入）的实例丢弃，不再复用。
- 图按亮度读（颜色按 zxing-cpp 的 `RGBToLum` 换算），透明的像素当作白色；JPEG 直接取亮度通道。一张图最多 33,554,432 像素、每边最多 65,535，超出报 `pixels`；不是 PNG 或 JPEG 报 `image`。
- `symbologies` 只找列出的码制，也让查找更快。码制名与生成的一致；GS1 数据（FNC1 在第一位）给 `gs1-128`、`gs1-qr`、`gs1-datamatrix`、`gs1-aztec`；只能读、不能生成的码制（Micro QR、rMQR、MaxiCode、DataBar、Codabar、Code 93 等）也给出，契约列着全部名字，以后随读码器增多。
- 文字与码制标识：EAN-13、UPC-A、UPC-E 给 GTIN-13 的 13 位（ISO/IEC 15420 附录 B 的 `]E0`），UPC-A 就是以 0 开头的 EAN-13，只在只找 `upc-a` 时给 `upc-a`；ITF-14 给 14 位的 `itf`；码制标识是已经按 ECI 转成文字之后的，不带 ECI 的修饰符。
- 用例 `tests/cases/read.json` 由 `tests/make` 生成（`go run ./tests/make tests`，测试重新生成并逐字节核对）：取编码用例的模块（它们由下一节的参照核对过）画成图，期望的是画进去的内容与它按契约的写法（码制标识、GTIN-13、GS1 的元素串），不是读码器读出的；生成器不调用 Gear 的代码。位置随读码器而异，用例不比（文件的 `echo`），`TestReadPositions` 核对它落在画出的码的四角附近。

## 用例怎样核对

每个用例写明期望值的出处（`source`）：GS1 通用规范与 ISBN 的例题写网址，其余是 `reference`，由 `tests/sources/` 里别的实现的输出核对。参照的输出由 `bench/vectors` 写，头部 `reference` 写明 `name`（与 `candidates.yaml` 里的候选名一字不差，小写后是文件名的前缀）、`version`、`runtime` 与 `settings`（在 `bench/` 下 `go run -tags native ./vectors`，要 C/C++ 编译器；改了用例或换了参照的版本就重跑，文件里手写的 `differs` 与 `skip` 按用例保留），`reference_test.go` 逐条与用例比：每个用例一条，只比参照表达得出的字段（`not_expressed` 写明其余的为什么不比），条目的 `differs` 写明参照答得不同的理由、`skip` 写明整条不比的理由；缺用例、重复、没写理由、写了不同却一致的，测试都报错。

- `tests/sources/zxing-cpp-encode-linear.json`、`zxing-cpp-encode-matrix.json`：zxing-cpp 3.2.1（C++，经 cgo）把每个能编的用例的模块画成图读回；向量里的模块要与用例的相同（不同说明向量过时），读出的就是用例的 `data`（二维码是值；UPC-A 读成以 0 开头的 EAN-13，UPC-E 读成它的 GTIN-13，附加码随主码读出，GS1 带码制标识 `]C1`、`]Q3`、`]d2` 或 `]z1` 与元素串，`input: hex` 比字节）。编不成的用例与汉信码（zxing-cpp 不读）跳过。
- `tests/sources/zint-encode-linear.json`、`zint-encode-matrix.json`：Zint 2.16.0（C，经 cgo）按同样的码制、选项与 Gear 报出的纠错等级、尺寸、掩模和 ECI 编每个用例。比两项：都编得成或都拒绝（Gear 更严的 7 个用例在 `differs` 写明理由：Zint 会补 0、转大写或收标准不收的字符，改了数据）；都编得成的比模块，PDF417 每行按 Gear 画三行高，一维码不比附加码前的空白宽度与 Code 39 宽单元的倍数（标准都允许一个范围）。模块不同只许出现在尺寸相同的码上，理由是 Zint 选了别的码集或编码模式（标准留给编码器选），Gear 的码由 zxing-cpp 读回核对；汉信码没有开源读码器（anyd 只读 1 至 3 版），模块与 Zint 逐个相同。带 Logo 的用例是 Gear 自己的功能，不问 Zint。
- 标准里印的码逐个模块核对（`ops/worked_test.go`，图由 Zint 的测试转录）：ISO/IEC 18004 图 1、图 29 与附录 I，ISO/IEC 16022 图 1、O.2、R.1，ISO/IEC 15438 图 1 与附录 Q，ISO/IEC 24778 图 1、G.2 与 I.1，ISO/IEC 20830 图 1 与附录 K 的 K.4、K.6、K.7、K.8，GS1 通用规范里的 GS1 QR 与 GS1 DataMatrix 各一个。

## 候选与选择

用 devkit 的 `gearbench` 量（用法与 `bench/` 的约定见 devkit 的 README），原始输出在 `bench/results/`。`bench/cases` 按部分选用例：编码的部分取 `tests/cases` 里除纠错等级外不设选项的有效用例，各候选都能照样写；读码的部分由 `bench/readimages` 生成。每个候选一个适配包 `bench/adapt/<候选>`：`Prepare` 在计时之外把用例转成它的输入，`Run` 是计时的调用。比的是从值到模块的编码（不画图）；对错在计时之外判：一维码与 QR、Data Matrix、Aztec 用 gozxing 的读码器读出来比（它与 gozxing 的写码器不共用代码），PDF417 用 `bench/compare` 里的读码程序（gozxing 没有 PDF417 读码器），汉信码比模块是否与用例的相同（用例的模块就是 Zint 的）。gozxing 写 Code 39 与 ITF、boombuler/barcode 写 ITF 时，校验字符由适配层按标准算好加上（模 43、GS1 模 10），它们本身不加或算错。Zint 2.16.0 的 C 源码原样放在 `bench/zint/`（BSD-3-Clause），经 cgo 调用，只在 `bench/` 里用。跑 bench 要 C 编译器。

读码（“从图片与扫描件里找出并识读多个码”）比的是现成的读码器。输入有两种：`bench/readimages` 用 Gear 的编码器与 `tests/make/scene` 合成的图（清晰、模糊、倾斜、反光、一图多码，各部分的做法写在 `candidates.yaml`），与 ZXing 的 blackbox 测试里的实拍照片（`bench/images/zxing/`，取自 zxing/zxing 的提交 c89b958f，Apache-2.0，许可与 NOTICE 一起放着，期望的文字原样保留）。zxing-cpp 3.2.1 的读码部分原样放在 `bench/zxingcpp/`（Apache-2.0，内含 BSD-3-Clause 的 libzueci）。WebAssembly 的候选就是 Gear 的读码器：`bench/adapt/zxingwasm` 取清单列出的 `zxing.wasm`（先在本地构建，或从发布下载）。经 cgo 调 zxing-cpp 的候选要 C++ 编译器，放在构建标签 `native` 后面：测量时 `GOFLAGS=-tags=native`，不带标签时 bench 照样能编译。

只有至少两个候选通过适配的部分计时（launchpad Gear 规范 2.3 节）：Code 39、ITF、QR、Data Matrix、PDF417、Aztec 与五个按识别率比的读码部分；Code 128 与 GS1-128、EAN 与 UPC、汉信码、清晰图像只有一个候选通过适配（别的缺功能，或是 Gear 不开的 cgo），不计时。计时的部分每个通过适配的候选有一个常驻内存程序 `bench/footprint/<候选>-<部分>`，都只调 `bench/footprint/measure`：读进这一部分的用例、反复跑、释放用例后量堆；经 C 分配内存的候选（Zint、经 cgo 的 zxing-cpp）用 `bench/footprint/measure/cheap` 的 `RunC`，另加 C 堆（glibc 的 `mallinfo2`）的增长。没通过适配的候选（QR 的 boombuler/barcode、skip2/go-qrcode、yeqown/go-qrcode，Data Matrix 的 boombuler/barcode 与 gozxing，PDF417 与 Aztec 的 boombuler/barcode）不计时，没有常驻内存程序，只报用例通过数；它们早先的读数留在 `candidates.yaml`。`bench/load` 给 `gearbench -load` 量每个加载单位的加载，每个单位都量。

结论：编码的 9 个部分用自己的实现，复查时判为足够强（`candidates.yaml` 的 `strong`，带数字）：用例全过，每个值 0.4–48 µs、常驻约 25–100 KB，换实现对项目没有实际差别，所以不再找新的候选。比自己的快的候选都不适配或要 cgo：gozxing 写 Data Matrix 两轮都快约 37%，boombuler/barcode 写 PDF417 快约 35%，两者都写不了要 ECI 的文字；Zint 写 Aztec 快约 24%，要 cgo。ITF 里用例全过的 gozxing 读数有高有低：每个值慢约 12%、常驻约 9 倍，CPU 时间少约 7%、分配少 63%，都在 1 µs 以内，按性能相当留自己的实现，定下来的是差一个量级的常驻内存（它的 `why`）。当初自己写的理由各部分写在 `rewrite`：多数是现成的实现都缺功能或要 cgo；QR、Data Matrix、PDF417 与 Aztec 里用例全过、又能不带 C 工具链进 Gear 的候选要慢几倍到几十倍；Code 39 与 ITF 是重写代价很低的小算法。读码用 zxing-cpp 编成的 WASM：读对的最多，与 cgo 版一样；cgo 版快 1.9 至 2.7 倍，但 Gear 不开 cgo，这份读数留给确实需要的项目。读码按五类找过候选（`search`），没测的各有明显落后的理由。Rust 的候选（qrcode、fast_qr、datamatrix、rxing，经 cgo 与 WASM）读数与对比程序在标签 `tried/rust`。各候选不选的理由写在 `candidates.yaml` 的 `why`。

跟随的上游：编码照各码制的 ISO/IEC 标准与 GS1 通用规范写（`candidates.yaml` 各部分的 `refs`），用 Zint（https://github.com/zint/zint）与 zxing-cpp 核对；读码器是 zxing-cpp（https://github.com/zxing-cpp/zxing-cpp），钉在 3.2.1。Zint 与 zxing-cpp 每次发布新版本时对照一次：读它的发布说明，换上新版本重跑 `bench/vectors` 与测试；GS1 通用规范每年 1 月出新版，届时核对定长 AI 表与 GS1-128 的长度。

波动：最近一次测量（`bench/results/2026-12-06-c95a0de`，性能电源模式）两轮时别的程序分别占用约 0.92 与 0.28 个核。同一份代码两轮相差：读码部分、Aztec 与 PDF417 在 5% 以内；每个值更快的编码部分第一轮偏高得多，Code 39 约 30%（887 → 685 ns），QR 约 20%（48 → 40 µs），Data Matrix 约 12%，按原样记下。比较只看同一轮里的比值，上面的差距两轮都在。ITF 差得近，单独用 `gearbench -quiet 1` 重测（`bench/results/itf-quiet`，别的程序不超过 0.28 个核），同一份代码两轮相差约 1%，记的是这次的读数。常驻内存由每部分自己的程序量，只带这一部分，所以比更早的读数（整个 Gear 约 100 KB）小。汉信码、清晰图像等不计时的部分留着更早的读数。

什么时候复测：换 Go 主版本、wazero 或 zxing-cpp 的版本；改了某个部分的编码路径；读码出现新的候选（尤其是纯 Go 的读码器）；或项目考虑改用 cgo。编码的部分足够强，只在改了它的编码路径、或用例不再全过时才重新比。

## 版本

Go 1.27.4。

## 许可证

Apache-2.0。
