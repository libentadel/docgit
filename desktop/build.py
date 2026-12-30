"""Build a local Qt desktop executable, resource bundle and matching Rust CLI."""
from pathlib import Path
from subprocess import check_call, check_output
from zipfile import ZipFile, ZipInfo
from xml.sax.saxutils import escape
import argparse
import shutil

here = Path(__file__).resolve().parent
root = here.parent
study = root / 'design-studies'
args = argparse.ArgumentParser()
args.add_argument('--test', action='store_true', help='Build the isolated desktop integration test')
test = args.parse_args().test
out = root / 'target' / ('desktop-test' if test else 'desktop')
out.mkdir(parents=True, exist_ok=True)
cli = root / 'target' / 'release'
check_call(['cargo', 'build', '--locked', '--release'], cwd=root)
shutil.copy2(cli / 'docgit', out / 'docgit.new')
(out / 'docgit.new').replace(out / 'docgit')

# The guide uses real inputs with stable ZIP timestamps and unchanged anchors.
picture = """<w:r><w:br/><w:drawing>
<wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<wp:extent cx="5486400" cy="1828800"/><wp:docPr id="1" name="Bale Mountains"/>
<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:nvPicPr><pic:cNvPr id="0" name="bale.png"/><pic:cNvPicPr/></pic:nvPicPr>
<pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="5486400" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
</pic:pic></a:graphicData></a:graphic>
</wp:inline></w:drawing></w:r>"""

def fixture(side, sites, month, km, days, habitat, budget, handover):
    lines = [
        'Bale Mountains', 'Monitoring the Ethiopian wolf on the Sanetti Plateau',
        'Study design',
        f'The team will monitor wolf activity across the Sanetti Plateau. Visit {sites} sites in {month}. Each site will be visited at dawn and again before sunset.',
        'Survey routes',
        f'Observers will follow marked paths in pairs. Each route covers {km} kilometres. They will record the time and location of every sighting.',
        'Observations',
        f'Begin at the first confirmed den sighting. Monitor each pack for {days} days. Repeat the count at the end of the season.',
        'Field notes',
        f'Use the same checklist at each station. Record {habitat}. Photographs should include a scale reference.',
        'Field logistics',
        f'Travel allowance: {budget} ETB. The allowance includes fuel and local transfers.',
        'Data handover',
        f'Check the coordinates against the route map. Submit field notes {handover}. Keep a second copy with the field coordinator.',
    ]
    body = ''
    for i, text in enumerate(lines):
        fmt = '<w:rPr><w:b/><w:sz w:val="36"/></w:rPr>' if i % 2 == 0 else ''
        drawing = picture if i == 1 else ""
        body += f'<w:p><w:r>{fmt}<w:t>{escape(text)}</w:t></w:r>{drawing}</w:p>'
    with ZipFile(out / f'{side}.docx', 'w') as z:
        z.writestr(ZipInfo('[Content_Types].xml'), '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="png" ContentType="image/png"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr(ZipInfo('_rels/.rels'), '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
        z.writestr(ZipInfo('word/media/bale.png'), (study / 'assets/bale.png').read_bytes())
        z.writestr(ZipInfo('word/_rels/document.xml.rels'), '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/bale.png"/></Relationships>')
        z.writestr(ZipInfo('word/document.xml'), f'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>')

fixture('base', 'four', 'March', 'two', 14, 'vegetation cover', '6,000', 'each week')
fixture('left', 'six', 'March', 'three', 21, 'vegetation cover', '7,500', 'each Friday')
fixture('right', 'four', 'May', 'two', 28, 'vegetation cover and rainfall', '8,000', 'each week')

# Share the approved design tokens, fonts and symbols with the offline study.
assets = study / 'assets'
css = (study / 'src/style.css').read_text().replace('url(@', 'url(')
(out / 'study.css').write_text(css)
shell = (here / 'ui/index.html').read_text()
(out / 'index.html').write_text(shell.replace('__ICONS__', (assets / 'icons.svg').read_text()))
files = [out / n for n in ['index.html','study.css','base.docx','left.docx','right.docx']]
files += sorted((here / 'ui').glob('*.js')) + [here / 'ui/desktop.css', here / 'docgit.svg']
if test: files.append(here / "integration.js")
files += sorted(assets.glob('*.woff2')) + [assets / 'bale.webp']
(out / 'desktop.qrc').write_text('<RCC><qresource prefix="/app">' + ''.join(
    f'<file alias="{p.name}">{escape(str(p))}</file>' for p in files) + '</qresource></RCC>')
(out / 'LICENSES.txt').write_text('\n'.join(p.read_text() for p in sorted(assets.glob('LICENSE*.txt'))))
qtbin = Path(check_output(['qmake6', '-query', 'QT_INSTALL_LIBEXECS'], text=True).strip())
check_call([qtbin / 'rcc', '--binary', 'desktop.qrc', '-o', 'docgit.rcc.new'], cwd=out)
(out / 'docgit.rcc.new').replace(out / 'docgit.rcc')
check_call(['qmake6', here / 'docgit.pro'] + (['CONFIG+=integration'] if test else []), cwd=out)
check_call(['make', '-j2'], cwd=out)
print(out / 'DocGit')
