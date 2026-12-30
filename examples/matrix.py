"""Exercise structural, annotated and media-rich documents with python-docx and optionally Writer."""
from pathlib import Path
from zipfile import ZipFile
from docx import Document
import tempfile,subprocess,sys,json,io,zlib,struct,binascii
root=Path(__file__).resolve().parents[1]
out=Path(tempfile.mkdtemp(prefix="matrix-",dir=root/"target"))
print(out,flush=True)
def cli(*cmd):
    return subprocess.check_output([root/"target/debug/docgit",*cmd],cwd=out,text=True).strip()
def pixel(color):
    def block(tag,data):
        return struct.pack(">I",len(data))+tag+data+struct.pack(">I",binascii.crc32(tag+data))
    return b"\x89PNG\r\n\x1a\n"+block(b"IHDR",struct.pack(">IIBBBBB",1,1,8,2,0,0,0))+block(b"IDAT",zlib.compress(bytes([0,color,0,0])))+block(b"IEND",b"")
def make(test,side):
    d=Document()
    if test=="move":
        lines=["Summary","Purpose","Field methods","Results","Closing remarks"]
        if side=="left":lines.insert(2,lines.pop(0))
        if side=="right":lines[-1]="Next steps"
        for line in lines:d.add_paragraph(line)
    elif test=="combine":
        d.add_paragraph({"left":"Visit six sites in March","right":"Visit four sites in May","base":"Visit four sites in March"}[side])
        from docx.opc.constants import RELATIONSHIP_TYPE as RT
        from docx.oxml import OxmlElement
        from docx.oxml.ns import qn
        p=d.add_paragraph()
        url="https://example.org/"+("updated" if side=="right" else "original")
        link=OxmlElement("w:hyperlink")
        link.set(qn("r:id"),p.part.relate_to(url,RT.HYPERLINK,is_external=True))
        link.append(p.add_run("Field notes")._r)
        p._p.append(link)
    elif test=="annotated":
        d.add_comment(d.add_paragraph("Check me").runs[0],text="Retain this comment",author="Editor")
        d.add_picture(io.BytesIO(pixel(255 if side=="right" else 0)))
        t=d.add_table(rows=2,cols=2)
        t.cell(0,0).merge(t.cell(0,1)).text="Location"
        t.cell(1,0).text="Hawassa" if side=="left" else "Addis"
        t.cell(1,1).text="7500" if side=="right" else "6000"
    else:
        for line in {"base":["Start","Keep","Remove","End"],"left":["Start","Insert","Keep","Remove","End"],"right":["Start","Keep","End"]}[side]:
            d.add_paragraph().add_run(line).bold=True
    d.save(out/f"{test}-{side}.docx")

def check(path,test,writer=False):
    d=Document(path)
    if test=="combine":
        assert d.paragraphs[0].text=="Visit six sites in May"
        assert d.paragraphs[1].hyperlinks[0].address=="https://example.org/updated"
    elif test=="move":
        assert [p.text for p in d.paragraphs]==["Purpose","Field methods","Summary","Results","Next steps"]
    elif test=="annotated":
        assert d.tables[0].cell(1,0).text=="Hawassa" and d.tables[0].cell(1,1).text=="7500"
        assert len(d.comments)==1 and "Retain this comment" in d.comments.get(0).text
        assert len(d.inline_shapes)==1
        if not writer:
            assert ZipFile(path).read("word/media/image1.png")==pixel(255)
    else:
        assert [p.text for p in d.paragraphs]==["Start","Insert","Keep","End"]
        assert all(p.runs[0].bold for p in d.paragraphs)
files=[]
for test in ["structural","annotated","move","combine"]:
    cli("init",test)
    for side in ["base","left","right"]:
        make(test,side)
        cli("capture",test,f"{test}-{side}.docx",*(["--new"] if side=="base" else ["--parent","1"]))
    args=[test,"--base","1","--left","2","--right","3"]
    r=json.loads(cli("review",*args,"--json"))
    cli("review",*args,"--html",test+".html")
    assert not r["draft_blocked"],r["draft_blocked"]
    picks=["left","right"]
    if test=="move":picks=["left","left","right"]
    if test=="combine":picks=["combined","right"]
    if test=="annotated":
        assert r["annotations"]["base"]["comments"][0]["text"]=="Retain this comment"
        assert r["annotations"]["base"]["anchors"] and r["annotations"]["base"]["merged_cells"]
        assert len(r["image_changes"])==1
        picks.append("right")
    (out/"decisions").write_text(json.dumps(dict(review_id=r["review_id"],choices=picks)))
    result=out/(test+".docx")
    cli("draft",*args,"--decisions","decisions","--out",result)
    files.append(result)
    check(result,test)
    print("Verified",result,flush=True)
if len(sys.argv)>1:
    writer=out/"resaved"
    writer.mkdir()
    subprocess.run([sys.argv[1],"-env:UserInstallation="+(out/"profile").as_uri(),"--headless","--convert-to","docx","--outdir",writer,*files],timeout=90,check=True)
    for path in files:
        check(writer/path.name,path.stem,True)
        print("Writer verified",path.name)
