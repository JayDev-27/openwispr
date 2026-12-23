"""Writes the .DS_Store that gives the installer window its background, size and icon positions.

Doing this directly, rather than scripting Finder, needs no permissions and works on a build server.
Usage: layout.py <mounted volume>
"""
import os, plistlib, struct, subprocess, sys

vol = os.path.realpath(sys.argv[1])
name, art = os.path.basename(vol), ".background/background.tiff"
W, H, TITLE = 720, 460, 28


def pascal(s, n):
    b = s.encode("mac_roman")[: n - 1]
    return bytes([len(b)]) + b.ljust(n - 1, b"\0")


def alias():
    f, d = os.stat(f"{vol}/{art}"), os.stat(f"{vol}/.background")
    mac = lambda t: int(t) + 2082844800
    u = lambda s: struct.pack(">H", len(s)) + s.encode("utf-16-be")
    body = struct.pack(">H28sI2sHI64sII4s4shhI2s10s", 0, pascal(name, 28), mac(os.stat(vol).st_birthtime), b"H+", 5, d.st_ino,
                       pascal("background.tiff", 64), f.st_ino, mac(f.st_birthtime), b"", b"", -1, -1, 0, b"", b"")
    for tag, data in [(0, b".background"), (1, struct.pack(">I", d.st_ino)), (2, f"{name}:.background:background.tiff".encode()),
                      (14, u("background.tiff")), (15, u(name)), (18, f"/{art}".encode()), (19, vol.encode())]:
        body += struct.pack(">hH", tag, len(data)) + data + b"\0" * (len(data) % 2)
    body += struct.pack(">hH", -1, 0)
    return struct.pack(">4sHH", b"", len(body) + 8, 2) + body


def bookmark():
    js = """ObjC.import('Foundation'); function run(a) {
      const u = $.NSURL.fileURLWithPath(a[0]);
      return u.bookmarkDataWithOptionsIncludingResourceValuesForKeysRelativeToURLError(0, $(), $(), null).base64EncodedStringWithOptions(0).js }"""
    import base64
    return base64.b64decode(subprocess.check_output(["osascript", "-l", "JavaScript", "-e", js, f"{vol}/{art}"]))


blob = lambda b: b"blob" + struct.pack(">I", len(b)) + b
plist = lambda d: blob(plistlib.dumps(d, fmt=plistlib.FMT_BINARY))
at = lambda x, y: blob(struct.pack(">II", x, y) + b"\xff" * 6 + b"\0\0")
records = [
    (".", b"bwsp", plist({"ShowStatusBar": False, "ShowToolbar": False, "ShowTabView": False, "ShowPathbar": False, "ShowSidebar": False,
                          "ContainerShowSidebar": False, "WindowBounds": f"{{{{240, 200}}, {{{W}, {H + TITLE}}}}}"})),
    (".", b"icvl", b"typeicnv"),
    (".", b"icvp", plist({"viewOptionsVersion": 1, "backgroundType": 2, "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
                          "backgroundImageAlias": alias(), "gridOffsetX": 0.0, "gridOffsetY": 0.0, "gridSpacing": 100.0, "arrangeBy": "none",
                          "showIconPreview": False, "showItemInfo": False, "labelOnBottom": True, "textSize": 13.0, "iconSize": 112.0, "scrollPositionX": 0.0, "scrollPositionY": 0.0})),
    (".", b"pBBk", blob(bookmark())),
    (".", b"vSrn", b"long" + struct.pack(">I", 1)),
    # Normally invisible; parked below the window for people whose Finder shows hidden files.
    (".background", b"Iloc", at(180, 900)), (".DS_Store", b"Iloc", at(300, 900)), (".VolumeIcon.icns", b"Iloc", at(420, 900)),
    ("Applications", b"Iloc", at(540, 238)), ("Open Wispr.app", b"Iloc", at(180, 238)),
]
records.sort(key=lambda r: (r[0].lower(), r[1]))
leaf = struct.pack(">II", 0, len(records)) + b"".join(struct.pack(">I", len(n)) + n.encode("utf-16-be") + k + v for n, k, v in records)
assert len(leaf) <= 4096, len(leaf)
# A buddy-allocated file: tree header at 32, bookkeeping at 2048, one leaf at 4096. Addresses carry log2(size) in the low bits.
info = struct.pack(">II", 3, 0) + struct.pack(">III", 2048 | 11, 32 | 5, 4096 | 12).ljust(1024, b"\0")
info += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
info += b"".join(struct.pack(">II", 1, 1 << n) if 6 <= n <= 10 or 13 <= n <= 30 else struct.pack(">I", 0) for n in range(32))
head = b"Bud1" + struct.pack(">III", 2048, 2048, 2048) + bytes.fromhex("0000100c000000870000200b00000000")
tree = struct.pack(">IIIII", 2, 0, len(records), 1, 4096)
data = (head + tree).ljust(2048, b"\0") + info.ljust(2048, b"\0") + leaf.ljust(4096, b"\0")
with open(f"{vol}/.DS_Store", "wb") as f:
    f.write(b"\0\0\0\1" + data)
