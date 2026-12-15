"""Writes the JPEG 2000 files of jpx-matrix/ and its manifest jpx-matrix.tsv, which the oracle tests
of src/scan/jpx read.

Every case is encoded with opj_compress from the openjpeg-tools package (libopenjp2-tools on
Debian) over a small synthetic picture, and covers one feature of the codestream: resolution
levels, progression orders, tiles, precincts, code-block sizes and modes, layers, markers,
subsampling, offsets, odd sizes, bit depths, component counts, and the boxes of a JP2 file. The
manifest holds the name, the file, the width and height, and the number of components of each
case. The large pages of jpx-large/ and their manifest jpx-large.tsv come from the same run. Run
`python3 jpx-matrix.py` in this folder.
"""

import os
import re
import struct
import subprocess
import tempfile
import zlib

from PIL import Image

OUT = "jpx-matrix"


def lcg(seed):
    state = seed
    while True:
        state = (state * 1103515245 + 12345) & 0x7FFFFFFF
        yield state >> 16


def scene(width, height, seed, depth=8):
    """A picture with gradients, a disc, strokes, and a little noise, as rows of samples."""
    noise = lcg(seed)
    top = (1 << depth) - 1
    rows = []
    for y in range(height):
        row = []
        for x in range(width):
            value = 40 + (x * 150) // max(width, 1) + (y * 40) // max(height, 1)
            dx, dy = x - width * 0.6, y - height * 0.45
            if dx * dx + dy * dy < (min(width, height) * 0.3) ** 2:
                value = 230 - (x + y) % 40
            if (x // 5 + y // 7) % 9 == 0 and x % 5 < 2:
                value = 15
            value += next(noise) % 7 - 3
            value = max(0, min(255, value))
            row.append(value * top // 255)
        rows.append(row)
    return rows


def write_pnm(path, planes, depth=8):
    height, width = len(planes[0]), len(planes[0][0])
    channels = len(planes)
    magic = {1: b"P5", 3: b"P6"}[channels]
    maxval = (1 << depth) - 1
    data = bytearray(magic + b"\n%d %d\n%d\n" % (width, height, maxval))
    for y in range(height):
        for x in range(width):
            for plane in planes:
                if depth > 8:
                    data += struct.pack(">H", plane[y][x])
                else:
                    data.append(plane[y][x])
    open(path, "wb").write(data)


def write_raw(path, planes, depth=8):
    data = bytearray()
    for plane in planes:
        for row in plane:
            for value in row:
                data += struct.pack(">H", value) if depth > 8 else bytes([value])
    open(path, "wb").write(data)


def subsampled(planes, factors):
    out = []
    for plane, (fx, fy) in zip(planes, factors):
        out.append([row[::fx] for row in plane[::fy]])
    return out


def run(arguments):
    done = subprocess.run(arguments, capture_output=True)
    if done.returncode != 0:
        print("skipped:", " ".join(arguments[3:]), done.stderr.decode().strip().splitlines()[-1:])
    return done.returncode == 0


def opj_crc(path, reduce):
    """The CRC-32 of the 8-bit samples opj_decompress writes at a reduction, or "-"."""
    with tempfile.TemporaryDirectory() as work:
        target = os.path.join(work, "out.pnm")
        done = subprocess.run(["opj_decompress", "-i", path, "-o", target, "-r", str(reduce)], capture_output=True)
        written = [name for name in os.listdir(work)]
        if done.returncode != 0 or len(written) != 1:
            return "-"
        data = open(os.path.join(work, written[0]), "rb").read()
    found = re.match(rb"P[56]\s+(?:#[^\n]*\n\s*)?(\d+)\s+(\d+)\s+(\d+)\s", data)
    if not found or found.group(3) != b"255":
        return "-"
    return "%08x" % zlib.crc32(data[found.end() :])


def boxes_of(data):
    at = 0
    while at < len(data):
        (length,) = struct.unpack(">I", data[at : at + 4])
        yield data[at + 4 : at + 8], data[at + 8 : at + length]
        at += length


def make_box(kind, payload):
    return struct.pack(">I", 8 + len(payload)) + kind + payload


def with_palette(data, entries):
    boxes = list(boxes_of(data))
    header = dict(boxes)[b"jp2h"]
    image_header = dict(boxes_of(header))[b"ihdr"]
    colour = make_box(b"colr", bytes([1, 0, 0]) + struct.pack(">I", 16))
    palette = struct.pack(">HB", len(entries), 3) + bytes([7, 7, 7])
    for entry in entries:
        palette += bytes(entry)
    mapping = b"".join(struct.pack(">HBB", 0, 1, column) for column in range(3))
    inner = make_box(b"ihdr", image_header) + colour + make_box(b"pclr", palette) + make_box(b"cmap", mapping)
    return b"".join(make_box(kind, inner if kind == b"jp2h" else payload) for kind, payload in boxes)


def with_enumerated_space(data, space):
    boxes = list(boxes_of(data))
    header = dict(boxes)[b"jp2h"]
    parts = []
    for kind, payload in boxes_of(header):
        if kind == b"colr":
            payload = bytes([1, 0, 0]) + struct.pack(">I", space)
        parts.append(make_box(kind, payload))
    return b"".join(make_box(kind, b"".join(parts) if kind == b"jp2h" else payload) for kind, payload in boxes)


def codestream_of(data):
    """The offset and length of the codestream of a file, or of the whole bare codestream."""
    if data[:2] == b"\xff\x4f":
        return 0, len(data)
    at = 0
    while at < len(data):
        (length,) = struct.unpack(">I", data[at : at + 4])
        if data[at + 4 : at + 8] == b"jp2c":
            return at + 8, at + length
        at += length
    raise ValueError("no codestream")


def split_packets(body):
    """The packets of a tile-part written with SOP and EPH markers, as (sop, header, body)."""
    starts = []
    at = body.find(b"\xff\x91\x00\x04")
    while at != -1:
        starts.append(at)
        at = body.find(b"\xff\x91\x00\x04", at + 6)
    starts.append(len(body))
    packets = []
    for first, last in zip(starts, starts[1:]):
        packet = body[first:last]
        eph = packet.find(b"\xff\x92")
        packets.append((packet[:6], packet[6:eph + 2], packet[eph + 2 :]))
    return packets


def marker_segment(marker, payload):
    return b"\xff" + bytes([marker]) + struct.pack(">H", len(payload) + 2) + payload


def packed_headers(data, mode, chunk):
    """The codestream of `data` with the packet headers moved into PPT or PPM markers."""
    start, end = codestream_of(data)
    stream = data[start:end]
    at = 2
    main = bytearray(stream[:2])
    while stream[at + 1] != 0x90:
        (length,) = struct.unpack(">H", stream[at + 2 : at + 4])
        main += stream[at : at + 2 + length]
        at += 2 + length
    parts = []
    while at + 12 <= len(stream) and stream[at + 1] == 0x90:
        tile, size, index, count = struct.unpack(">HIBB", stream[at + 4 : at + 12])
        part_end = at + size if size else len(stream)
        cursor = at + 12
        markers = bytearray()
        while stream[cursor + 1] != 0x93:
            (length,) = struct.unpack(">H", stream[cursor + 2 : cursor + 4])
            markers += stream[cursor : cursor + 2 + length]
            cursor += 2 + length
        packets = split_packets(stream[cursor + 2 : part_end])
        parts.append((tile, index, count, bytes(markers), packets))
        at = part_end
    headers = [b"".join(header for _, header, _ in packets) for *_, packets in parts]
    out = bytearray(main)
    if mode == "ppm":
        blob = b"".join(struct.pack(">I", len(header)) + header for header in headers)
        for number, piece in enumerate(range(0, len(blob), chunk)):
            out += marker_segment(0x60, bytes([number]) + blob[piece : piece + chunk])
    for (tile, index, count, markers, packets), header in zip(parts, headers):
        body = b"".join(sop + payload for sop, _, payload in packets)
        extra = b""
        if mode == "ppt":
            for number, piece in enumerate(range(0, len(header), chunk)):
                extra += marker_segment(0x61, bytes([number]) + header[piece : piece + chunk])
        size = 12 + len(markers) + len(extra) + 2 + len(body)
        out += b"\xff\x90" + struct.pack(">HHIBB", 10, tile, size, index, count)
        out += markers + extra + b"\xff\x93" + body
    out += b"\xff\xd9"
    return data[:start] + bytes(out) + (b"" if end == len(data) else data[end:])


CASES = []


def case(name, width, height, components=1, args=(), depth=8, form="pnm", seed=1, ext="j2k", post=None, factors=None):
    CASES.append((name, width, height, components, list(args), depth, form, seed, ext, post, factors))


for levels in range(1, 7):
    case("gray-lossless-r%d" % levels, 96, 80, args=["-n", str(levels)], ext="jp2")
    case("gray-lossy-r%d" % levels, 96, 80, args=["-n", str(levels), "-I", "-r", "12"])
    case("rgb-lossless-r%d" % levels, 64, 48, 3, ["-n", str(levels)], ext="jp2")
    case("rgb-lossy-r%d" % levels, 64, 48, 3, ["-n", str(levels), "-I", "-r", "10"], ext="jp2")
for order in ("LRCP", "RLCP", "RPCL", "PCRL", "CPRL"):
    case("gray-order-%s" % order.lower(), 96, 80, args=["-p", order, "-n", "4", "-c", "[32,32]", "-b", "16,16"])
    case("rgb-order-%s" % order.lower(), 64, 48, 3, ["-p", order, "-n", "3", "-c", "[32,32]", "-b", "16,16"])
    case("rgb-order-%s-tiled-layers" % order.lower(), 64, 48, 3, ["-p", order, "-n", "3", "-t", "32,32", "-r", "8,4,1"])
    case("rgb-order-%s-lossy-precincts" % order.lower(), 64, 48, 3, ["-p", order, "-n", "4", "-I", "-r", "8", "-c", "[16,16],[16,16],[32,32]"])
for name, args in [
    ("tiled-32", ["-t", "32,32", "-n", "5"]),
    ("tiled-odd", ["-t", "40,24", "-n", "3"]),
    ("tiled-lossy", ["-t", "32,32", "-I", "-r", "10", "-n", "5"]),
    ("tiles-one-row", ["-t", "96,16", "-n", "4"]),
    ("tiles-one-column", ["-t", "16,80", "-n", "4"]),
    ("tiles-tiny", ["-t", "8,8", "-n", "2"]),
]:
    case("gray-%s" % name, 96, 80, args=args)
for name, args in [
    ("precinct-64", ["-c", "[64,64]"]),
    ("precinct-small", ["-c", "[16,16],[16,16],[32,32]", "-b", "16,16"]),
    ("precinct-8", ["-c", "[8,8]", "-b", "4,4", "-n", "3"]),
    ("precinct-halving", ["-c", "[64,64],[32,32]", "-n", "4", "-b", "16,16"]),
    ("precinct-2x4", ["-c", "[2,4],[2,4]", "-n", "1", "-b", "4,4"]),
    ("precinct-4x4-levels", ["-c", "[4,4],[4,4],[4,4]", "-n", "2"]),
    ("precinct-4x2-lossy-layers", ["-c", "[4,2],[4,2]", "-n", "1", "-b", "4,4", "-I", "-r", "6,3"]),
]:
    case("gray-%s" % name, 96, 80, args=args)
for blocks in ("4,4", "8,8", "16,16", "32,32", "64,16", "16,64", "4,64", "64,4", "32,8", "8,32", "64,64"):
    case("gray-block-%s" % blocks.replace(",", "x"), 96, 80, args=["-b", blocks])
    case("gray-lossy-block-%s" % blocks.replace(",", "x"), 96, 80, args=["-b", blocks, "-I", "-r", "10"])
for mode in (1, 2, 4, 8, 16, 32, 3, 5, 9, 33, 12, 36, 63, 41, 21):
    case("gray-mode-%d" % mode, 96, 80, args=["-M", str(mode)])
    case("gray-lossy-mode-%d" % mode, 96, 80, args=["-M", str(mode), "-I", "-r", "8"])
    case("rgb-mode-%d-layers" % mode, 48, 32, 3, ["-M", str(mode), "-r", "12,4,1", "-b", "16,16"])
for name, args in [
    ("layers-3", ["-r", "16,8,1"]),
    ("layers-5-lossy", ["-I", "-r", "30,20,12,6,3"]),
    ("layers-psnr", ["-I", "-q", "28,34,40"]),
    ("sop", ["-SOP"]),
    ("eph", ["-EPH"]),
    ("sop-eph-layers", ["-SOP", "-EPH", "-r", "10,4,1", "-c", "[32,32]"]),
    ("tile-parts-r", ["-TP", "R", "-t", "48,40", "-n", "4"]),
    ("tile-parts-l", ["-TP", "L", "-r", "12,6,1", "-t", "48,40", "-n", "4"]),
    ("tile-parts-c", ["-TP", "C"]),
    ("plt", ["-PLT"]),
    ("tlm", ["-TLM", "-TP", "R"]),
    ("plt-tlm-tiled", ["-PLT", "-TLM", "-t", "48,40", "-TP", "R", "-n", "4"]),
    ("guard-bits-4", ["-I", "-r", "8", "-GuardBits", "4"]),
    ("guard-bits-0", ["-GuardBits", "1"]),
    ("roi-5", ["-ROI", "c=0,U=5"]),
    ("roi-13-lossy", ["-ROI", "c=0,U=13", "-I", "-r", "8"]),
    ("poc", ["-n", "4", "-POC", "T0=0,0,1,2,1,LRCP/T0=2,0,1,4,1,RLCP"]),
    ("poc-three", ["-n", "5", "-r", "10,4,1", "-POC", "T0=0,0,2,3,1,RLCP/T0=0,0,3,5,1,CPRL/T0=3,0,3,5,1,LRCP"]),
    ("image-offset", ["-d", "5,3"]),
    ("image-offset-tiled", ["-d", "9,7", "-t", "32,32", "-n", "5"]),
    ("tile-offset", ["-d", "9,7", "-T", "4,2", "-t", "32,32", "-n", "5"]),
    ("tile-offset-lossy", ["-d", "13,5", "-T", "13,5", "-t", "40,30", "-I", "-r", "10", "-n", "4"]),
]:
    case("gray-%s" % name, 96, 80, args=args)
for name, args in [
    ("layers-3", ["-r", "16,8,1"]),
    ("sop-eph", ["-SOP", "-EPH"]),
    ("tile-parts-r", ["-TP", "R", "-t", "32,32", "-n", "5"]),
    ("plt-tlm", ["-PLT", "-TLM"]),
    ("no-mct", ["-mct", "0"]),
    ("lossy-no-mct", ["-mct", "0", "-I", "-r", "10"]),
    ("offset", ["-d", "5,3", "-t", "32,32", "-n", "5"]),
    ("poc", ["-n", "4", "-POC", "T0=0,0,1,2,3,LRCP/T0=2,0,1,4,3,CPRL"]),
]:
    case("rgb-%s" % name, 64, 48, 3, args)
for width, height in [(1, 1), (1, 7), (7, 1), (7, 9), (33, 17), (1000, 3), (3, 300), (2, 2), (17, 33)]:
    levels = str(min(3, min(width, height).bit_length()))
    case("size-%dx%d" % (width, height), width, height, args=["-n", levels])
    case("size-%dx%d-lossy" % (width, height), width, height, args=["-n", levels, "-I", "-r", "4"])
    case("size-%dx%d-rgb" % (width, height), width, height, 3, ["-n", levels])
    if min(width, height) >= 2:
        case("size-%dx%d-tiled" % (width, height), width, height, args=["-n", "2", "-t", "8,8"])
case("gray-tall", 33, 300, args=["-n", "5"])
case("gray-tall-lossy", 40, 300, args=["-n", "5", "-I", "-r", "8"])
case("gray-wide-lossy", 300, 40, args=["-n", "5", "-I", "-r", "8"])
case("gray-big-lossy-small-blocks", 200, 160, args=["-n", "5", "-I", "-r", "40", "-b", "8,8"])
case("rgb-tall-lossy", 40, 260, 3, ["-n", "5", "-I", "-r", "12"])
case("gray-tall-tiled", 100, 300, args=["-n", "4", "-t", "64,128", "-I", "-r", "12"])
case("gray-tall-precincts", 60, 300, args=["-n", "5", "-c", "[32,32]", "-b", "16,16", "-p", "PCRL"])
for rows in (65, 66, 67, 68, 129, 130, 131, 132):
    case("strip-edge-%d" % rows, 20, rows, args=["-n", "2"])
    case("strip-edge-%d-lossy" % rows, 20, rows, args=["-n", "2", "-I", "-r", "6"])
for mode, chunk in (("ppt", 100000), ("ppt", 300), ("ppm", 100000), ("ppm", 250)):
    case("gray-%s-%d" % (mode, chunk), 96, 80, args=["-SOP", "-EPH", "-r", "10,4,1", "-c", "[32,32]", "-b", "16,16"], post=("packed", mode, chunk))
    case("rgb-tiled-%s-%d" % (mode, chunk), 64, 48, 3, ["-SOP", "-EPH", "-t", "32,32", "-n", "4", "-TP", "R"], post=("packed", mode, chunk))
    case("gray-lossy-tiled-%s-%d" % (mode, chunk), 96, 80, args=["-SOP", "-EPH", "-I", "-r", "10", "-t", "48,40", "-n", "4", "-TP", "L", "-p", "RPCL"], post=("packed", mode, chunk))
case("gray-16bit", 48, 40, args=["-n", "3"], depth=16)
case("gray-16bit-lossy", 48, 40, args=["-n", "3", "-I", "-r", "6"], depth=16)
case("gray-12bit", 48, 40, args=["-n", "3"], depth=12)
case("rgb-12bit", 32, 24, 3, ["-n", "3"], depth=12)
case("gray-4bit", 48, 40, args=["-n", "3"], depth=4)
case("gray-1bit", 48, 40, args=["-n", "2"], depth=1)
case("rgba", 64, 48, 4, ["-n", "3"], form="png", ext="jp2")
case("rgba-lossy", 64, 48, 4, ["-n", "3", "-I", "-r", "10"], form="png", ext="jp2")
case("graya", 64, 48, 2, ["-n", "3"], form="png", ext="jp2")
case("cmyk-raw", 32, 24, 4, ["-n", "3", "-mct", "0"], form="raw", factors=[(1, 1)] * 4)
case("five-components-raw", 32, 24, 5, ["-n", "3", "-mct", "0"], form="raw", factors=[(1, 1)] * 5)
case("two-components-raw", 32, 24, 2, ["-n", "3"], form="raw", factors=[(1, 1)] * 2)
case("gray-j2k", 64, 48, args=["-n", "4"])
case("sub-420", 64, 48, 3, ["-n", "3", "-mct", "0"], form="raw", factors=[(1, 1), (2, 2), (2, 2)])
case("sub-422", 64, 48, 3, ["-n", "3", "-mct", "0"], form="raw", factors=[(1, 1), (2, 1), (2, 1)])
case("sub-odd-size", 33, 21, 3, ["-n", "3", "-mct", "0"], form="raw", factors=[(1, 1), (2, 2), (2, 2)])
case("sub-420-lossy", 64, 48, 3, ["-n", "3", "-mct", "0", "-I", "-r", "10"], form="raw", factors=[(1, 1), (2, 2), (2, 2)])
case("sub-420-tiled", 64, 48, 3, ["-n", "2", "-mct", "0", "-t", "32,32"], form="raw", factors=[(1, 1), (2, 2), (2, 2)])
case("sub-gray-x2", 64, 48, 1, ["-n", "3"], form="raw", factors=[(2, 1)])
case("sub-offset", 64, 48, 3, ["-n", "3", "-mct", "0", "-d", "3,5"], form="raw", factors=[(1, 1), (2, 2), (2, 2)])
case("palette", 64, 48, args=["-n", "3"], ext="jp2", post=("palette", [((255 - 3 * i) % 256, (i * 7) % 256, i) for i in range(256)]))
case("sycc", 64, 48, 3, ["-n", "3", "-mct", "0"], ext="jp2", post=("space", 18))
case("cmyk-box", 32, 24, 4, ["-n", "3", "-mct", "0"], form="raw", ext="jp2", post=("space", 12), factors=[(1, 1)] * 4)


def build(directory):
    manifest = []
    for name, width, height, components, args, depth, form, seed, ext, post, factors in CASES:
        planes = [scene(width, height, seed + 17 * index, depth) for index in range(components)]
        with tempfile.TemporaryDirectory() as work:
            target = os.path.join(directory, "%s.%s" % (name, ext))
            if form == "pnm":
                source = os.path.join(work, "in.pgm" if components == 1 else "in.ppm")
                write_pnm(source, planes, depth)
                command = ["opj_compress", "-i", source, "-o", target] + args
            elif form == "png":
                source = os.path.join(work, "in.png")
                mode = {2: "LA", 3: "RGB", 4: "RGBA"}[components]
                image = Image.new(mode, (width, height))
                image.putdata([tuple(plane[y][x] for plane in planes) for y in range(height) for x in range(width)])
                image.save(source)
                command = ["opj_compress", "-i", source, "-o", target] + args
            else:
                source = os.path.join(work, "in.raw")
                write_raw(source, subsampled(planes, factors), depth)
                specification = ",".join(map(str, (width, height, components, depth))) + ",u@" + ":".join("%dx%d" % f for f in factors)
                command = ["opj_compress", "-i", source, "-o", target, "-F", specification] + args
            if ext == "jp2" and form == "raw":
                command[command.index("-o") + 1] = target
            if not run(command):
                continue
        if post:
            data = open(target, "rb").read()
            if post[0] == "palette":
                data = with_palette(data, post[1])
            elif post[0] == "packed":
                data = packed_headers(data, post[1], post[2])
            else:
                data = with_enumerated_space(data, post[1])
            open(target, "wb").write(data)
        size = os.path.getsize(target)
        assert size < 20000, (name, size)
        kind = "irreversible" if "-I" in args else "reversible"
        plain = post is None and depth == 8 and components in (1, 3) and form == "pnm"
        checks = [opj_crc(target, reduce) if plain and kind == "reversible" else "-" for reduce in range(3)]
        manifest.append((name, "%s.%s" % (name, ext), width, height, components, kind, *checks))
    return manifest


def large(directory):
    """Pages too big for the matrix, mostly white with a few features, which the tests of the
    memory a decode holds read: 1536 by 4096 gray, untiled and in tiles, a smooth lossy one, and a
    512 by 1024 one with 4 by 4 code-blocks in three layers."""
    listing = []
    width, height = 1536, 4096
    white = bytes([255]) * width
    rows = []
    for y in range(height):
        row = bytearray(white)
        for block in range(10):
            top = 150 + block * 350
            if top <= y < top + 30:
                left = 100 + (block * 211) % 1100
                row[left : left + 150] = bytes([20 + block]) * 150
        rows.append(bytes(row))
    smooth = bytearray()
    for y in range(height):
        smooth += bytes([(40 + x * 150 // width + y * 40 // height) & 255 for x in range(width)])
    with tempfile.TemporaryDirectory() as work:
        page = os.path.join(work, "page.pgm")
        open(page, "wb").write(b"P5\n%d %d\n255\n" % (width, height) + b"".join(rows))
        ramp = os.path.join(work, "ramp.pgm")
        open(ramp, "wb").write(b"P5\n%d %d\n255\n" % (width, height) + bytes(smooth))
        for name, source, args in [
            ("large-lossless", page, ["-n", "6"]),
            ("large-lossless-tiled", page, ["-n", "6", "-t", "512,512"]),
            ("large-lossy", ramp, ["-n", "6", "-I", "-r", "800"]),
        ]:
            target = os.path.join(directory, name + ".j2k")
            run(["opj_compress", "-i", source, "-o", target] + args)
            assert os.path.getsize(target) < 20000, (name, os.path.getsize(target))
            lossless = "-I" not in args
            checks = [opj_crc(target, reduce) if lossless else "-" for reduce in range(3)]
            listing.append((name, name + ".j2k", width, height, 1, "reversible" if lossless else "irreversible", *checks))
        small_width, small_height = 512, 1024
        textured = bytearray()
        for y in range(small_height):
            textured += bytes([(30 + x * 120 // small_width + y * 60 // small_height + (x * 7 + y * 13) % 11 * 3) & 255 for x in range(small_width)])
        layered = os.path.join(work, "layered.pgm")
        open(layered, "wb").write(b"P5\n%d %d\n255\n" % (small_width, small_height) + bytes(textured))
        target = os.path.join(directory, "large-small-blocks-layers.j2k")
        run(["opj_compress", "-i", layered, "-o", target, "-n", "6", "-I", "-b", "4,4", "-r", "100,50,25"])
        assert os.path.getsize(target) < 20000, os.path.getsize(target)
        listing.append(("large-small-blocks-layers", "large-small-blocks-layers.j2k", small_width, small_height, 1, "irreversible", "-", "-", "-"))
    return listing + sparse(directory)


def sparse(directory):
    """A white page of 1000 by 1400 with 20 black pixels, in 4 by 4 code-blocks under precincts
    that take in a whole band, lossless and lossy. Each has about 87000 code-blocks and fewer than
    3600 bytes, and its packets exclude nearly every block in a few bits."""
    listing = []
    width, height = 1000, 1400
    noise = lcg(7)
    rows = [bytearray([255]) * width for _ in range(height)]
    for _ in range(20):
        x = ((next(noise) << 15) | next(noise)) % width
        y = ((next(noise) << 15) | next(noise)) % height
        rows[y][x] = 0
    with tempfile.TemporaryDirectory() as work:
        page = os.path.join(work, "page.pgm")
        open(page, "wb").write(b"P5\n%d %d\n255\n" % (width, height) + b"".join(map(bytes, rows)))
        for name, args in [
            ("sparse-lossless", ["-n", "6", "-b", "4,4"]),
            ("sparse-lossy", ["-n", "6", "-b", "4,4", "-I", "-r", "400"]),
        ]:
            target = os.path.join(directory, name + ".j2k")
            run(["opj_compress", "-i", page, "-o", target] + args)
            assert os.path.getsize(target) < 3600, (name, os.path.getsize(target))
            lossless = "-I" not in args
            checks = [opj_crc(target, reduce) if lossless else "-" for reduce in range(3)]
            listing.append((name, name + ".j2k", width, height, 1, "reversible" if lossless else "irreversible", *checks))
    return listing


def main():
    os.makedirs(OUT, exist_ok=True)
    manifest = build(OUT)
    os.makedirs("jpx-large", exist_ok=True)
    listing = large("jpx-large")
    with open("jpx-large.tsv", "w") as out:
        for row in listing:
            out.write("\t".join(map(str, row)) + "\n")
    with open("jpx-matrix.tsv", "w") as out:
        for row in manifest:
            out.write("\t".join(map(str, row)) + "\n")
    print(len(manifest), "cases")


main()
