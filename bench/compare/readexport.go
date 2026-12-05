package compare

var ReadParts = []string{"清晰图像", "模糊", "倾斜", "反光", "一图多码", "实拍照片"}

type ExportedInput struct {
	Width, Height int
	Pix           []byte
	Partial       bool
	Want          string
}

func ReadInputs(part string) ([]ExportedInput, error) {
	parts, err := Find([]string{part})
	if err != nil {
		return nil, err
	}
	var out []ExportedInput
	for _, in := range parts[0].Inputs() {
		out = append(out, ExportedInput{in.Image.Rect.Dx(), in.Image.Rect.Dy(), in.Image.Pix, in.Partial, in.Want})
	}
	return out, nil
}
