# barcode

- 契约：[`contract/openapi.yaml`](contract/openapi.yaml)；清单：[`gear.yaml`](gear.yaml)。
- 各语言的实现都要通过的用例：`tests/cases/`。
- Go：`github.com/ZhijieGears/barcode`；`barcode.New()` 实现生成的 `gen.Handler`，launchpad 在进程内直接调，远程调用用 `gen.Client`，签名相同。
- 单独运行：`gear-barcode serve --socket PATH` 或 `--port N`；`/healthz`、`/manifest` 与 `Gear-Timeout` 头来自 [gearkit](https://github.com/ZhijieGears/gearkit)。

功能目录分给这个 Gear 的功能：

- 一维码生成：Code128、EAN-13、UPC、Code39、ITF
- 二维码生成：QR、DataMatrix、PDF417、Aztec、汉信码，带 Logo 与配色
- 从图片与扫描件里找出并识读多个码：模糊、倾斜、反光

每个功能做到了哪一步、依据哪些标准与法规、比过哪些候选、选了哪个：[`candidates.yaml`](candidates.yaml)。

## 性能目标

## 候选与选择

用 devkit 的 `gearbench` 量（用法与 `bench/` 的约定见 devkit 的 README），原始输出在 `bench/results/`。

## 版本

Go 1.27.4。

## 许可证

Apache-2.0。
