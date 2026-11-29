# OCR 模型目录（本地预置，不提交）

桌面端 `ocr-ocrs` feature 使用纯 Rust `ocrs-cjk` + RTen/ONNX。模型文件不随仓库提交，
构建前在本机执行一次：

```bash
bash scripts/download-ocr-models.sh
```

生成的文件：

- `text-detection.onnx`：文本检测模型（PaddleOCR DB 格式）
- `text-recognition.onnx`：文本识别模型（PP-OCRv5 CJK）
- `recognition-config.json`：官方 PP-OCRv5 识别模型配置，仅用于生成字符集，不随包分发
- `alphabet.txt`：识别模型字符集，必须与模型训练字典逐字一致

脚本用 Python 标准库 `json` 解析字典，不需要 `pyyaml`。

模型缺失时 `ocr_image` 返回 `OCR_MODEL_NOT_PACKED`，UI 应引导手动录入。
构建期不会联网下载，断网 CI 可直接构建默认 feature。
