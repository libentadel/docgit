"""Generate an isolated sample vault and offline report with the debug binary."""
from pathlib import Path
from subprocess import check_output
from zipfile import ZipFile
from tempfile import mkdtemp
from xml.sax.saxutils import escape

root = Path(__file__).resolve().parents[1]
folder = Path(mkdtemp(prefix="review-", dir=root / "target"))

def cli(*args):
    return check_output([root / "target/debug/docgit", *args], cwd=folder, text=True).strip()

def sample(name, sites, date, budget):
    lines = ["Field research proposal", f"The pilot will cover {sites} sites.",
             f"Interviews begin in {date}.", "Resources",
             f"The proposed budget is {budget} birr.", "የምርምር ዕቅድ"]
    body = "".join(f"<w:p><w:r><w:t>{escape(s)}</w:t></w:r></w:p>" for s in lines)
    with ZipFile(folder / name, "w") as z:
        z.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr("_rels/.rels", '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
        z.writestr("word/document.xml", f'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>')

cli("init", "vault")
sample("sent.docx", 4, "March", "60,000")
sample("left.docx", 6, "March", "75,000")
sample("right.docx", 4, "April", "80,000")
base = cli("capture", "vault", "sent.docx", "--new")
left = cli("capture", "vault", "left.docx", "--parent", base)
right = cli("capture", "vault", "right.docx", "--parent", base)
cli("review", "vault", "--base", base, "--left", left, "--right", right, "--html", "review.html")
print(folder / "review.html")
