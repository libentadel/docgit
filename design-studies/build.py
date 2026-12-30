"""Rebuild the single-file demo offline with Python 3."""
from pathlib import Path
from base64 import b64encode
root = Path(__file__).resolve().parent
def read(f):
    return (root/f).read_text()
app = read("src/frame.html").replace("__CSS__",read("src/style.css")).replace("__ICONS__",read("assets/icons.svg")).replace("__JS__",read("src/ui.js"))
for f in ("ui.woff2","editorial.woff2","mono.woff2","bale.webp"):
    mime = "font/woff2" if f.endswith("woff2") else "image/webp"
    app=app.replace("@"+f, "data:"+mime+";base64,"+b64encode((root/"assets"/f).read_bytes()).decode())
licenses="\n".join(p.read_text() for p in sorted((root/"assets").glob('LICENSE*')))
(root/"DocGit.html").write_text(app.replace("__CREDITS__",licenses.replace("--","—")))
