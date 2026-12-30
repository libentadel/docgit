"""Read public fixture bytes directly from python-docx v1.2.0's source tarball.
No extraction or editor automation. Only aggregate results leave the workspace.
"""
import hashlib, json, subprocess, sys, tarfile, tempfile
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import re

exe=Path(__file__).resolve().parents[1]/"target/release/docgit"
src=Path(sys.argv[1])
with tempfile.TemporaryDirectory() as temp:
    d=Path(temp)
    def cli(*args):
        return subprocess.check_output([exe,*map(str,args)],cwd=d,timeout=12,stderr=subprocess.PIPE)
    cli("init","vault")
    result={"version":cli("--version").decode().strip(),"archive_sha256":hashlib.sha256(src.read_bytes()).hexdigest(),
            "source":"https://github.com/python-openxml/python-docx/tree/v1.2.0",
            "files":0,"restored":0,"unchanged_review":0,"identical_export":0,"review_only":{},"errors":{},"edit_eligible":0,"edited":0,"edit_review_only":{}}
    with tarfile.open(src) as archive:
        for item in archive:
            if not item.isfile() or not item.name.endswith(".docx"): continue
            data=archive.extractfile(item).read()
            if len(data)>32*1024**2: raise ValueError(item.name)
            result["files"]+=1
            (d/"input.docx").write_bytes(data)
            rev=int(cli("capture","vault","input.docx","--new"))
            cli("restore","vault",rev,"--out","restore.docx")
            assert (d/"restore.docx").read_bytes()==data
            (d/"restore.docx").unlink()
            result["restored"]+=1
            opts=["vault","--base",rev,"--left",rev,"--right",rev]
            try:
                report=json.loads(cli("review",*opts,"--json"))
                assert not report["changes"] and not report["changed_parts"]
                assert all(c["kind"]=="manual_review" for c in report["table_changes"])
                result["unchanged_review"]+=1
                if report["draft_blocked"]:
                    result["review_only"][item.name]=report["draft_blocked"]
                    continue
                (d/"decisions").write_text(json.dumps(dict(review_id=report["review_id"],choices=[])))
                cli("draft",*opts,"--decisions","decisions","--out","copy.docx")

                with ZipFile(d/"input.docx") as a, ZipFile(d/"copy.docx") as b:
                    assert sorted(a.namelist())==sorted(b.namelist())
                    assert all(a.read(n)==b.read(n) for n in a.namelist())
                (d/"copy.docx").unlink()
                result["identical_export"]+=1
                # Change exactly one nonblank text node without serializing
                # the remainder. Check every output part against that revision.
                with ZipFile(d/"input.docx") as orig:
                    xml=orig.read("word/document.xml")
                    text=re.search(rb"<w:t(?: [^>]*)?>(?=[^<]*[^\s<])[^<]+</w:t>",xml)
                    if not text: continue
                    result["edit_eligible"]+=1
                    at=xml.index(b">",text.start())+1
                    changed=xml[:at]+b"Edited "+xml[at:]
                    with ZipFile(d/"edit.docx","w",ZIP_DEFLATED) as dest:
                        for name in orig.namelist():dest.writestr(name,changed if name=="word/document.xml" else orig.read(name))
                edit=int(cli("capture","vault","edit.docx","--parent",rev))
                opts[4]=edit
                r=json.loads(cli("review",*opts,"--json"))
                if r["draft_blocked"]:
                    result["edit_review_only"][item.name]=r["draft_blocked"]
                    continue
                picks=["left"]*sum(len(r[k]) for k in ("changes","table_changes","style_changes","image_changes","link_changes"))
                assert picks, item.name
                (d/"decisions").write_text(json.dumps(dict(review_id=r["review_id"],choices=picks)))
                cli("draft",*opts,"--decisions","decisions","--out","edited.docx")
                with ZipFile(d/"edit.docx") as a, ZipFile(d/"edited.docx") as b:
                    assert set(a.namelist())==set(b.namelist())
                    assert all(a.read(n)==b.read(n) for n in a.namelist())
                (d/"edited.docx").unlink()
                result["edited"]+=1
            except subprocess.CalledProcessError as e:
                if e.returncode!=1: raise
                result["errors"][item.name]=e.stderr.decode()[:160]
    cli("verify","vault")
    print(json.dumps(result,indent=2))
