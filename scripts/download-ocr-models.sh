#!/usr/bin/env bash
# 预置桌面端 OCR 模型。构建期不联网；本脚本只在开发机手动执行。
# 依赖：curl、python3（或 python）+ pyyaml。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$ROOT/apps/desktop/src-tauri/resources/models"
mkdir -p "$DEST"

HF_BASE="${HF_BASE:-https://huggingface.co/marsena/paddleocr-onnx-models/resolve/main}"
REC="${REC_MODEL:-PP-OCRv5_server_rec_infer.onnx}"
REC_YML="${REC_YML:-PP-OCRv5_server_rec_infer.yml}"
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
fetch "$REC_YML" "$HF_BASE/$REC_YML"
fetch "$DET" "$HF_BASE/$DET"

PYTHON_BIN="${PYTHON_BIN:-python3}"
if ! command -v "$PYTHON_BIN" >/dev/null 2>&1; then
  PYTHON_BIN="python"
fi
if ! "$PYTHON_BIN" -c 'import yaml' >/dev/null 2>&1; then
  echo "installing pyyaml for $PYTHON_BIN"
  "$PYTHON_BIN" -m pip install --quiet pyyaml
fi
"$PYTHON_BIN" - "$DEST/$REC_YML" "$DEST/alphabet.txt" <<'PY'
import sys
import yaml

yml_path, out_path = sys.argv[1], sys.argv[2]
with open(yml_path, encoding="utf-8") as f:
    cfg = yaml.safe_load(f)
chars = cfg["PostProcess"]["character_dict"]
fixed = [c[0] if len(c) > 1 else c for c in chars]
if cfg["PostProcess"].get("use_space_char", True):
    fixed.append(" ")
with open(out_path, "w", encoding="utf-8") as f:
    f.write("".join(fixed))
print(f"wrote {out_path} ({len(fixed)} chars)")
PY

cp "$DEST/$REC" "$DEST/text-recognition.onnx"
cp "$DEST/$DET" "$DEST/text-detection.onnx"
echo "OCR models ready in $DEST"
