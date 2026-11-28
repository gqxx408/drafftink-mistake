#!/usr/bin/env bash
# 从 Tauri 生成的 .deb 中提取二进制，用 flatpak-builder 产出 .flatpak。
# Tauri 2 的 bundle.targets 不支持 flatpak，官方推荐先构建 .deb 再自行打包。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEB="${1:-}"

if [[ -z "$DEB" || ! -f "$DEB" ]]; then
  echo "用法: bash scripts/build-flatpak.sh <path/to/Mistaka*.deb>" >&2
  exit 1
fi

# 脚本稍后会 cd 到临时工作目录，先固定为绝对路径，避免相对路径失效。
DEB="$(realpath "$DEB")"

WORK="$ROOT/target/flatpak-build"
OUT="$ROOT/target/release/bundle/flatpak"
rm -rf "$WORK"
mkdir -p "$WORK/sources" "$OUT"

cd "$WORK"
ar x "$DEB"
tar xf data.tar.*

BIN="$(find data/usr/bin -maxdepth 1 -type f -print -quit 2>/dev/null)"
if [[ -z "$BIN" ]]; then
  echo "未在 deb 中找到 /usr/bin 可执行文件" >&2
  exit 1
fi
cp "$BIN" sources/mistaka
cp "$ROOT/packaging/flatpak/com.mistaka.app.desktop" sources/
cp "$ROOT/packaging/flatpak/com.mistaka.app.png" sources/

cat > "$WORK/com.mistaka.app.yml" <<'YAML'
id: com.mistaka.app
runtime: org.freedesktop.Platform
runtime-version: '24.08'
sdk: org.freedesktop.Sdk
command: mistaka
finish-args:
  - --socket=wayland
  - --socket=fallback-x11
  - --device=dri
  - --share=ipc
  - --filesystem=home
modules:
  - name: mistaka
    buildsystem: simple
    build-commands:
      - install -Dm755 mistaka /app/bin/mistaka
      - install -Dm644 com.mistaka.app.desktop /app/share/applications/com.mistaka.app.desktop
      - install -Dm644 com.mistaka.app.png /app/share/icons/hicolor/256x256/apps/com.mistaka.app.png
    sources:
      - type: file
        path: mistaka
      - type: file
        path: com.mistaka.app.desktop
      - type: file
        path: com.mistaka.app.png
YAML

flatpak-builder --repo="$WORK/repo" --force-clean "$WORK/build" "$WORK/com.mistaka.app.yml"
flatpak build-bundle "$WORK/repo" "$OUT/Mistaka.flatpak" com.mistaka.app

echo "完成：$OUT/Mistaka.flatpak"
