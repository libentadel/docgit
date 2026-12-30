"""Exercise the actual Qt page, WebChannel, Rust engine and vault offline."""
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

root = Path(__file__).resolve().parents[1]
bin_dir = root / 'target/desktop-test'
work = Path(tempfile.mkdtemp(prefix='desktop-check-',dir=root / 'target'))
print(work, flush=True)
for name in ['base.docx','left.docx','right.docx']:
    shutil.copyfile(bin_dir / name, work / name)

for name, props, amount in [('special','','five'),('changed','<w:rPr><w:b/></w:rPr>','seven'),('protected','','five')]:
    with ZipFile(work / (name+'.docx'), 'w') as doc:
        doc.writestr('word/document.xml',f'''<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r>{props}<w:t>Amount &lt;img src="never"&gt;</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>{amount}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>''')
        if name=='protected':doc.writestr('word/styles.xml','<different/>')
env = dict(os.environ, QT_QPA_PLATFORM='offscreen', QT_QUICK_BACKEND='software',
           XDG_CONFIG_HOME=str(work/'config'), XDG_CACHE_HOME=str(work/'cache'),
           XDG_DATA_HOME=str(work/'local'), HOME=str(work))
subprocess.run([bin_dir/'DocGit'], check=True, cwd=work, env=env, timeout=90)
assert (work/'restore.docx').read_bytes()==(work/'base.docx').read_bytes()
with ZipFile(work/'draft.docx') as doc:
    assert doc.read('word/media/bale.png')==(root/'design-studies/assets/bale.png').read_bytes()
    xml = doc.read('word/document.xml').decode()
    for text in ['six sites in May.', 'three kilometres', '21 days', 'and rainfall', '8,000 ETB', 'each Friday']:
        assert text in xml, text
for folder in ['vault','backup']:
    subprocess.run([bin_dir/'docgit','verify',folder],cwd=work,check=True)
print('Desktop integration passed')
