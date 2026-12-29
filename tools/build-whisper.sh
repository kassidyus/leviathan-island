#!/bin/bash
# Сборка assets/whisper.exe из whisper.cpp v1.9.6 (Linux, mingw-w64). Нужна, только если меняешь версию.
set -e
T=$(cd "$(dirname "$0")" && pwd); cd "$(mktemp -d)"
curl -L https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/refs/tags/v1.9.6 | tar xz
sed -i "1i #include \"$T/shim.h\"" whisper.cpp-1.9.6/ggml/src/ggml-cpu/ggml-cpu.c
cmake -S whisper.cpp-1.9.6 -B b -G Ninja -DCMAKE_TOOLCHAIN_FILE="$T/tc.cmake" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON -DGGML_OPENMP=OFF -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF
ninja -C b whisper-cli
cp b/bin/whisper-cli.exe "$T/../assets/whisper.exe"
