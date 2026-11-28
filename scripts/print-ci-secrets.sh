#!/usr/bin/env bash
# 在本机运行，把输出的两个 base64 值填入 GitHub Repository Secrets。
# 不要把本脚本输出贴到聊天或提交到仓库。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "== MISTAKA_KEYSTORE_BASE64 =="
base64 "$ROOT/apps/android/keystore/mistaka-release.jks" | tr -d '\n'
echo
echo
echo "== MISTAKA_KEYSTORE_PROPERTIES_B64 =="
base64 "$ROOT/apps/android/keystore.properties" | tr -d '\n'
echo
