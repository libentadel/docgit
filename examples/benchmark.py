"""End-to-end release CLI timings including process startup. Stdlib only."""
import binascii, hashlib, io, json, platform, random, statistics, struct, subprocess, tempfile, time, zlib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

root=Path(__file__).resolve().parents[1]
exe=root/"target/release/docgit"
def png():
    def chunk(tag, data):
        return struct.pack(">I", len(data))+tag+data+struct.pack(">I", binascii.crc32(tag+data))
    rng=random.Random(8)
    pixels=b"".join(b"\0"+rng.randbytes(600*3) for _ in range(600))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",600,600,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(pixels))+chunk(b"IEND",b"")

def generate(kind,i,media):
    buf=io.BytesIO()
    def p(n):
        return f"<w:p><w:r><w:t>Observation {n} count {i if n==42 else n}</w:t></w:r></w:p>"
    body="".join(map(p,range(500)))
    if kind=="tables":
        body="<w:tbl>"+"".join("<w:tr>"+"".join("<w:tc>"+p(n+j)+"</w:tc>" for j in range(5))+"</w:tr>" for n in range(0,500,5))+"</w:tbl>"
    with ZipFile(buf,"w",ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml",'<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr("_rels/.rels",'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
        z.writestr("word/document.xml",f'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>')
        if kind=="media":
            z.writestr("word/media/image1.png",media)
    return buf.getvalue()

def measure(kind,media):
    with tempfile.TemporaryDirectory() as tmp:
        d=Path(tmp)
        def run(*args):
            start=time.perf_counter()
            output=subprocess.check_output([exe,*args],cwd=d)
            return output,(time.perf_counter()-start)*1000
        run("init","v")
        hashes=[]
        total=0
        times={"capture":[],"restore":[],"review":[]}
        for i in range(100):
            b=generate(kind,i,media)
            (d/"sample.docx").write_bytes(b)
            total+=len(b)
            hashes.append(hashlib.sha256(b).digest())
            out,t=run("capture","v","sample.docx",*(["--parent",str(i)] if i else ["--new"]))
            assert int(out)==i+1
            times["capture"].append(t)
        run("verify","v")
        for i,h in enumerate(hashes,1):
            _,t=run("restore","v",str(i),"--out","copy.docx")
            times["restore"].append(t)
            assert hashlib.sha256((d/"copy.docx").read_bytes()).digest()==h
            (d/"copy.docx").unlink()
        for i in range(30):
            out,t=run("review","v","--base","1","--left","50","--right","100","--json")
            rows=json.loads(out)["table_changes" if kind=="tables" else "changes"]
            assert len(rows)==1 and rows[0]["kind"]=="conflict"
            times["review"].append(t)
        stats=json.loads(run("stats","v")[0])
        return dict(kind=kind,original_bytes=total,restored=100,**stats,ms={k:{"median":round(statistics.median(v),2),"p95":round(sorted(v)[(95*len(v)-1)//100],2)} for k,v in times.items()})

if __name__=="__main__":
    print(json.dumps({"platform":platform.platform(),"version":subprocess.check_output([exe,"--version"],text=True).strip(),"results":[measure(k,png()) for k in ("text","tables","media")]},indent=2))
