// Command build builds and releases the data files of the Gear (gearkit datapack/build): go run ./data/build from
// the repository root.
package main

import (
	"os"
	"os/exec"

	"github.com/ZhijieGears/gearkit/go/datapack/build"

	"github.com/ZhijieGears/barcode"
)

const wasiSDK = "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/wasi-sdk-34.0-"

var recipes = map[string]build.Recipe{
	"zxing": {File: &build.File{
		Name: "zxing.wasm", Version: "3.2.1", License: "Apache-2.0 AND BSD-3-Clause",
		Attribution: "zxing-cpp 3.2.1 (https://github.com/zxing-cpp/zxing-cpp, Apache-2.0) with libzueci (BSD-3-Clause), " +
			"built for WebAssembly with wasi-sdk 34 by data/zxing/build.sh",
		// Addresses and sha256 digests as the GitHub releases zxing-cpp v3.2.1 and wasi-sdk-34 list them.
		Inputs: []build.Input{
			{
				Name: "zxing-cpp", URL: "https://github.com/zxing-cpp/zxing-cpp/releases/download/v3.2.1/zxing-cpp-3.2.1.tar.gz",
				SHA256: "a1e9612994c0e217b6511668f893e342378088773eb2454cad4e952d7403b7ce",
			},
			{
				Name: "wasi-sdk", Platform: "linux/amd64", URL: wasiSDK + "x86_64-linux.tar.gz",
				SHA256: "b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4",
			},
			{
				Name: "wasi-sdk", Platform: "linux/arm64", URL: wasiSDK + "arm64-linux.tar.gz",
				SHA256: "f7e243dff54d60bcc576e94d6166b69f410f2500ae4a9ceef34315be10e77971",
			},
			{
				Name: "wasi-sdk", Platform: "darwin/amd64", URL: wasiSDK + "x86_64-macos.tar.gz",
				SHA256: "87d27fa8adc68dee59bfbf2e22a6d34ef717c34d6bf1d8af2a56fc929d9ce0eb",
			},
			{
				Name: "wasi-sdk", Platform: "darwin/arm64", URL: wasiSDK + "arm64-macos.tar.gz",
				SHA256: "9c59398106b417f8f14913380fdf0097a8cc0ff4af9eb3ce0065a859e88d49e9",
			},
		},
		Build: func(inputs map[string]string, out string) error {
			cmd := exec.Command("bash", "data/zxing/build.sh", inputs["zxing-cpp"], inputs["wasi-sdk"], out) //nolint:gosec // the recipe's script and the inputs gearkit fetched by sha256
			cmd.Stdout, cmd.Stderr = os.Stderr, os.Stderr
			return cmd.Run()
		},
		SHA256: "c3d635ee11b1690e9c17a9b741542d59be16c0da121f32d4c1c15513f91d2b4d",
	}},
}

func main() { build.Main(barcode.Manifest, recipes) }
