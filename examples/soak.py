"""Exercise a long revision chain with repeatable data and full restore checks."""
from pathlib import Path
from benchmark import exe, generate
import hashlib, tempfile, subprocess, sys, json, time
n=int(sys.argv[1]) if len(sys.argv)>1 else 1000
start=time.monotonic()
with tempfile.TemporaryDirectory() as temp:
    d=Path(temp)
    def cli(*args):
        return subprocess.check_output([exe,*map(str,args)],cwd=d,timeout=120)
    cli("init","vault")
    expected=[]
    for i in range(n):
        data=generate("text",i,None)
        expected.append(hashlib.sha256(data).digest())
        (d/"sample.docx").write_bytes(data)
        rev=int(cli("capture","vault","sample.docx",*(["--new"] if not i else ["--parent",i])))
        assert rev==i+1
    cli("verify","vault")
    cli("backup","vault","--out","backup")
    cli("repack","backup","--out","packed")
    assert cli("history","packed")==cli("history","vault")
    for i,h in enumerate(expected,1):
        cli("restore","packed",i,"--out","out.docx")
        assert hashlib.sha256((d/"out.docx").read_bytes()).digest()==h
        (d/"out.docx").unlink()
    r=json.loads(cli("review","packed","--base",1,"--left",2,"--right",n,"--json"))
    assert r["changes"][0]["kind"]=="conflict"
    print(json.dumps(dict(revisions=n,matched_restores=n,seconds=round(time.monotonic()-start,2),
                          vault=json.loads(cli("stats","vault")),repacked=json.loads(cli("stats","packed"))),indent=2))
