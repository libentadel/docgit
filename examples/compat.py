"""Independent DOCX round trip. Run with python-docx installed, optionally --office /path/to/soffice."""
import argparse
import base64
import json
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile
from docx import Document
from docx.shared import Inches

args = argparse.ArgumentParser()
args.add_argument("--office", type=Path)
args.add_argument("--word", action="store_true", help="Windows desktop Word with pywin32")
args.add_argument("--inputs", type=Path, help="Folder with Word-saved base.docx, left.docx, right.docx from this fixture")
args = args.parse_args()
root = Path(__file__).resolve().parents[1]
exe = root/"target/debug/docgit"
if not exe.exists():
    exe = exe.with_suffix(".exe")
folder = Path(tempfile.mkdtemp(prefix="compat-", dir=root / "target"))
print(folder, flush=True)

def cli(*cmd):
    return subprocess.check_output([exe, *cmd], cwd=folder, text=True).strip()

def generate():
    img = folder/"pixel.png"
    img.write_bytes(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
    d = Document()
    d.sections[0].header.paragraphs[0].text = "DocGit trial"
    d.add_heading("Field study", level=1)
    p = d.add_paragraph()
    p.add_run("Research ").bold = True
    p.add_run("sites: 4").italic = True
    d.add_picture(str(img), width=Inches(0.25))
    table = d.add_table(rows=2, cols=2)
    table.style = "Table Grid"
    for c, text in zip(table._cells, ["Location", "Budget", "Addis", "6000"]):
        c.text = text
    d.add_paragraph("End of report")
    d.save(folder/"base.docx")
    for side in ("left","right"):
        doc = Document(folder/"base.docx")
        doc.core_properties.author = side
        if side=="left":
            doc.paragraphs[1].runs[1].text="sites: 6"
            doc.tables[0].cell(1,0).text="Hawassa"
        else:
            doc.tables[0].cell(1,1).text="7500"
        doc.save(folder/f"{side}.docx")
    return folder

def validate(file):
    doc = Document(file)
    assert doc.paragraphs[1].text=="Research sites: 6"
    assert doc.paragraphs[1].runs[0].bold and doc.paragraphs[1].runs[-1].italic
    assert len(doc.inline_shapes)==1
    assert "DocGit trial" in doc.sections[0].header.paragraphs[0].text
    assert [c.text for c in doc.tables[0].rows[1].cells]==["Hawassa","7500"]

def merge(src, name):
    cli("init",name)
    ids = [cli("capture",name,src/f"{s}.docx",*(["--new"] if s=="base" else ["--parent","1"])) for s in ("base","left","right")]
    opts=[name,"--base",ids[0],"--left",ids[1],"--right",ids[2]]
    cli("review",*opts,"--html",name+".html")
    report=json.loads(cli("review",*opts,"--json"))
    assert not report["draft_blocked"], (report["draft_blocked"],[p["path"] for p in report["changed_parts"]])
    rows=report["changes"]+report["table_changes"]
    assert [r["kind"] for r in rows]==["left","left","right"]
    decisions=folder/(name+".json")
    decisions.write_text(json.dumps(dict(review_id=report["review_id"],choices=["left","left","right"])))
    output=folder/(name+".docx")
    cli("draft",*opts,"--out",output,"--decisions",decisions)
    with ZipFile(src/"base.docx") as a, ZipFile(output) as b:
        assert set(a.namelist())==set(b.namelist())
        assert all(a.read(p)==b.read(p) for p in a.namelist() if p!="word/document.xml")
    validate(output)
    print("Verified",output,flush=True)
    return output

src=args.inputs.resolve() if args.inputs else generate()
draft=merge(src,"combined")
if args.office:
    def convert(dest,fmt,*files):
        dest.mkdir(exist_ok=True)
        subprocess.run([args.office,"-env:UserInstallation="+(folder/"profile").as_uri(),"--headless","--convert-to",fmt,"--outdir",dest,*files],check=True,timeout=90)
    lo=folder/"writer"
    convert(lo,"docx",draft,*[src/f"{s}.docx" for s in ("base","left","right")])
    validate(lo/draft.name)
    convert(lo,"pdf",draft)
    assert (lo/"combined.pdf").stat().st_size>0
    print("LibreOffice round trip and PDF render verified",flush=True)
    merged=merge(lo,"writer-merged")
    convert(lo,"docx",merged)
    validate(lo/merged.name)

if args.word:
    import win32com.client
    word = win32com.client.DispatchEx("Word.Application")
    try:
        word.AutomationSecurity = 3
        word.Visible = True
        print("Word version", word.Version)
        def resave(path):
            doc = word.Documents.Open(FileName=str(path), ReadOnly=True,
                                      AddToRecentFiles=False, OpenAndRepair=False)
            out = folder/("word-"+path.name)
            try:
                doc.SaveAs2(FileName=str(out), FileFormat=16, AddToRecentFiles=False)
            finally:
                doc.Close(SaveChanges=0)
            return out
        validate(resave(draft))
        print("Word read and resave verified", flush=True)
        ws = folder/"word"
        ws.mkdir()
        for stem in ("base","left","right"):
            resave(src/(stem+".docx")).rename(ws/(stem+".docx"))
        validate(resave(merge(ws,"word-merged")))
    finally:
        word.Quit(SaveChanges=0)
