#!/bin/bash
# Распознаватель русской речи (sherpa-onnx, Apache-2.0) и ONNX Runtime (MIT) для установщика.
set -e
cd "$(dirname "$0")/../assets"
N=sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-no-tts
[ -f sherpa.exe ] && [ -f onnxruntime.dll ] && exit 0
curl -fsSL --retry 5 -o s.tar.bz2 "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/$N.tar.bz2"
echo "156c0bc9d11c2e487988af145b1884e52b407930e4fbe5f0ff16fb65c7a639a8  s.tar.bz2" | sha256sum -c -
tar xjf s.tar.bz2 "$N/bin/sherpa-onnx-offline.exe" "$N/bin/onnxruntime.dll"
mv "$N/bin/sherpa-onnx-offline.exe" sherpa.exe
mv "$N/bin/onnxruntime.dll" onnxruntime.dll
rm -rf "$N" s.tar.bz2
