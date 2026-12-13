#!/usr/bin/env bash
# 预置桌面端 OCR 模型。构建期不联网；本脚本只在开发机或 CI 的可选 OCR 步骤执行。
# 依赖：curl、python3（或 python）。字典来自官方 config.json，用标准库 json 解析。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$ROOT/apps/desktop/src-tauri/resources/models"
mkdir -p "$DEST"

REC="${REC_MODEL:-PP-OCRv5_server_rec_infer.onnx}"
DET="${DET_MODEL:-PP-OCRv5_server_det_infer.onnx}"

# 国内网络对 huggingface.co 经常超时，保留主源并追加镜像回退。
PRIMARY_HF="${HF_BASE:-https://huggingface.co}"
MIRROR_HF="${HF_MIRROR_BASE:-https://hf-mirror.com}"
MODEL_REPO="marsena/paddleocr-onnx-models/resolve/main"
CONFIG_PATH="PaddlePaddle/PP-OCRv5_server_rec/resolve/main/config.json"

fetch() {
  local name="$1"
  shift
  local urls=("$@")
  local url tmp="$DEST/$name.part"
  if [ -f "$DEST/$name" ]; then
    echo "skip existing: $name"
    return
  fi
  for url in "${urls[@]}"; do
    echo "downloading $name from $url"
    rm -f "$tmp"
    if curl -fL --retry 1 --connect-timeout 12 --max-time 300 -o "$tmp" "$url"; then
      mv "$tmp" "$DEST/$name"
      return
    fi
  done
  rm -f "$tmp"
  echo "failed to download $name from all sources" >&2
  return 1
}

fetch "$REC" "$PRIMARY_HF/$MODEL_REPO/$REC" "$MIRROR_HF/$MODEL_REPO/$REC"
fetch "$DET" "$PRIMARY_HF/$MODEL_REPO/$DET" "$MIRROR_HF/$MODEL_REPO/$DET"
fetch "recognition-config.json" "$PRIMARY_HF/$CONFIG_PATH" "$MIRROR_HF/$CONFIG_PATH"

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
# PP-OCRv5 模型输出 18385 类 = CTC blank(1) + 字典(18383) + 空格(1)。
# ocrs-cjk 的 alphabet 不含 blank，因此必须补末尾 ASCII 空格，得到 18384 字符。
if " " not in fixed:
    fixed.append(" ")

with open(out_path, "w", encoding="utf-8") as f:
    f.write("".join(fixed))
print(f"wrote {out_path} ({len(fixed)} chars)")
PY

cp "$DEST/$REC" "$DEST/text-recognition.onnx"
cp "$DEST/$DET" "$DEST/text-detection.onnx"
echo "OCR models ready in $DEST"
