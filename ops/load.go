package ops

type Unit struct {
	Name string
	Load func()
}

func Units() []Unit {
	return []Unit{
		{"qr", func() { gfQR(); qrMasks() }},
		{"datamatrix", func() { gfDM() }},
		{"aztec", func() {
			gf16()
			gf64()
			gfDM()
			gf1024()
			gf4096()
		}},
		{"hanxin", func() { gfHanXin(); gf16(); hxMasks() }},
		{"font", func() { mono() }},
	}
}
