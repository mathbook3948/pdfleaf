#!/bin/bash
set -e
out="$(cd "$(dirname "$0")" && pwd)/jpeg-edges"
rm -rf "$out"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for size in 37x21 100x9 17x35 9x100; do
  python3 -I - "$size" "$work/src.ppm" <<'PY'
import math
import sys

width, height = map(int, sys.argv[1].split("x"))
rows = bytearray()
for y in range(height):
    for x in range(width):
        red = (x * 13 + y * 29) % 256
        green = 255 if (x // 7 + y // 3) % 2 else 10
        blue = int(127 + 120 * math.sin(x / 3 + y))
        rows += bytes([red, green, blue])
with open(sys.argv[2], "wb") as f:
    f.write(f"P6 {width} {height} 255\n".encode() + bytes(rows))
PY
  for sampling in 2x1,1x1,1x1 1x2,1x1,1x1 2x2,1x1,1x1 1x1,2x1,2x1 1x1,1x2,1x2 1x1,2x2,2x2; do
    name="${sampling//,/-}-$size"
    cjpeg -rgb -quality 90 -sample "$sampling" "$work/src.ppm" > "$out/$name.jpg"
    djpeg -pnm "$out/$name.jpg" > "$out/$name.ppm"
  done
done
