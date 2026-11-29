#!/usr/bin/env bash
# Reproduces every number in STATUS-v2.md on a Linux box with: rustc/cargo (1.75+), g++, python3 (numpy, pillow, moderngl),
# libosmesa6-dev, mesa-vulkan-drivers (lavapipe) for the software-GPU runs. Real GPUs work too (drop the VK_ICD line).
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"; WORK="${WORK:-$HERE/_work}"; mkdir -p "$WORK/src" "$WORK/out" && cd "$WORK"
export VK_ICD_FILENAMES=${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}
echo "== 1. f64 Rust reference checks (T1-T5, T7, T9, T10, T12) =="
cp "$HERE"/rust-reference/*.rs src/ && rustc --edition 2021 -O -o rcheck src/main.rs 2>&1 | grep -E '^error' -A8 || true
./rcheck                                   # 9 checks, about 1 minute on one core
./rcheck orders40                          # where the image-order edges must fall for the face-on scene
echo "== 2. time-domain checks (T11a-e) =="
[ -n "$SKIP_TIME" ] || ./rcheck time
echo "== 3. scenes: f64 reference renders + uniform dumps =="
cd out; for n in a06 faceon a0998 ergo_out ergo60 a0pitch; do ../rcheck gen $n $n; done; cd ..
echo "== 4. GLSL (C++/OSMesa), GLSL (Python/moderngl), WGSL (Rust/wgpu) =="
g++ -O2 -o harness "$HERE/harness/harness.cpp" -I"$HERE/harness" -lOSMesa
( cd "$HERE/wgpu" && cargo build --release --target-dir "$WORK/wgpu-target" )
cp "$HERE"/shaders/reference_v2.glsl "$HERE"/harness/compare.py "$HERE"/harness/t8b.py "$HERE"/harness/harness.py . ; cp out/* .
for s in "a06 160 90" "faceon 160 160" "a0998 96 54" "ergo_out 96 54"; do set -- $s
  ./harness reference_v2.glsl $1.scene.txt $1.gpu.f32 2>/dev/null
  "$WORK/wgpu-target/release/wgpuh" $1.scene.txt $1.wgpu.f32 2>/dev/null
  python3 harness.py reference_v2.glsl $1.scene.txt $1.py.f32 2>/dev/null
  python3 compare.py $1 $2 $3 | sed -n "1,4p"
done
echo "== 5. T8 image orders (needs faceon.ref/gpu) =="; python3 t8b.py
