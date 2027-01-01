"""Create and verify the unsigned GNU Windows x64 distribution."""
import hashlib
import sys
from pathlib import Path
import zipfile

base = Path(__file__).resolve().parent.parent
if len(sys.argv) != 3:
    raise SystemExit("Usage: package.py <folder with DLLs> <zip destination>")
dlls = Path(sys.argv[1])
archive = Path(sys.argv[2])
files = {
    "NovelFa-Native.exe": base/"target/x86_64-pc-windows-gnu/release/novelfa-native.exe",
    "WebView2Loader.dll": dlls/"WebView2Loader.dll",
    "pdfium.dll": dlls/"pdfium.dll",
    "README-FA.txt": base/"README-FA.txt",
}
files.update({f"licenses/{p.name}": p for p in sorted((base/"licenses").iterdir()) if p.is_file()})
digests = {}
with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=8) as z:
    for name, path in files.items():
        data = path.read_bytes()
        if name.endswith((".exe", ".dll")):
            pe = int.from_bytes(data[60:64], "little")
            assert data[:2] == b"MZ" and data[pe:pe+6] == b"PE\x00\x00\x64\x86", path
        digests[name] = hashlib.sha256(data).hexdigest()
        z.writestr(name, data)
    z.writestr("SHA256SUMS.txt", "".join(f"{digest}  {name}\r\n" for name, digest in digests.items()))
with zipfile.ZipFile(archive) as z:
    assert not z.testzip()
    for line in z.read("SHA256SUMS.txt").decode().splitlines():
        digest, name = line.split("  ", 1)
        assert hashlib.sha256(z.read(name)).hexdigest() == digest == digests[name]
print(archive, archive.stat().st_size, hashlib.sha256(archive.read_bytes()).hexdigest())
