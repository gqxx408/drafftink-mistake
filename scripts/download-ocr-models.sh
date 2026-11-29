#!/usr/bin/env bash
# 预置桌面端 OCR 模型。构建期不联网；本脚本只在开发机或 CI 的可选 OCR 步骤执行。
# 依赖：curl、python3（或 python）。字典来自官方 config.json，用标准库 json 解析。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$ROOT/apps/desktop/src-tauri/resources/models"
mkdir -p "$DEST"

HF_BASE="${HF_BASE:-https://huggingface.co/marsena/paddleocr-onnx-models/resolve/main}"
CONFIG_URL="${CONFIG_URL:-https://huggingface.co/PaddlePaddle/PP-OCRv5_server_rec/resolve/main/config.json}"
REC="${REC_MODEL:-PP-OCRv5_server_rec_infer.onnx}"
DET="${DET_MODEL:-PP-OCRv5_server_det_infer.onnx}"

fetch() {
  local name="$1" url="$2"
  if [ -f "$DEST/$name" ]; then
    echo "skip existing: $name"
    return
  fi
  echo "downloading $name from $url"
  curl -fL --retry 2 --connect-timeout 20 -o "$DEST/$name" "$url"
}

fetch "$REC" "$HF_BASE/$REC"
fetch "$DET" "$HF_BASE/$DET"
fetch "recognition-config.json" "$CONFIG_URL"

PYTHON_BIN="${PYTHON_BIN:-python3}"
if ! command -v "$PYTHON_BIN" >/dev/null 2>&1; then
  PYTHON_BIN="python"
fi

"$PYTHON_BIN" - "$DEST/recognition-config.json" "$DEST/alphabet.txt" <<'PY'
import json
import sys

config_path, out_path = sys.argv[1], sys.argv[2]
with open(config_path, encoding="utf-8") as f:
    cfg = json.load(f)

post = cfg["PostProcess"]
chars = post["character_dict"]
if not isinstance(chars, list) or not chars:
    raise SystemExit("config.json 中缺少 PostProcess.character_dict 列表")

# ocrs 把一个 label 映射为一个 Unicode 字符；多码点条目取首字符。
fixed = [c[0] if len(c) > 1 else c for c in chars]
if post.get("use_space_char", False) and " " not in fixed:
    fixed.append(" ")

with open(out_path, "w", encoding="utf-8") as f:
    f.write("".join(fixed))
print(f"wrote {out_path} ({len(fixed)} chars)")
PY

cp "$DEST/$REC" "$DEST/text-recognition.onnx"
cp "$DEST/$DET" "$DEST/text-detection.onnx"
echo "OCR models ready in $DEST"
