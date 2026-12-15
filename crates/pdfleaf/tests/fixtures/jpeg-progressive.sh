#!/bin/bash
set -e
out="$(cd "$(dirname "$0")" && pwd)/jpeg-progressive"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
rm -f "$out"/*.jpg "$out"/*.ppm
for case in 37x21:2x1,1x1,1x1 40x24:2x2,1x1,1x1 33x17:1x1,1x1,1x1; do
  size=${case%%:*}
  sampling=${case##*:}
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
  for scans in "$out"/*.scans; do
    name="$(basename "$scans" .scans)-${sampling//,/-}-$size"
    cjpeg -rgb -quality 90 -sample "$sampling" -scans "$scans" "$work/src.ppm" > "$out/$name.jpg"
    djpeg -pnm "$out/$name.jpg" > "$out/$name.ppm"
  done
done
