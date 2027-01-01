from pathlib import Path
from tempfile import gettempdir
from reportlab.pdfgen.canvas import Canvas
from zipfile import ZipFile
root=Path(gettempdir())
c=Canvas(str(root/'pages.pdf'))
for i in [1,2]:
    c.drawString(50,750,f'PDF sample - page {i}')
    c.circle(240,500,130,stroke=1,fill=0)
    c.showPage()
c.save()
with ZipFile(root/'comic.cbz','w') as out:
    out.write('tools/0.jpg','10.jpg')
    out.write('tools/1.jpg','2.jpg')
with ZipFile(root/'mixed.epub','w') as out:
    out.writestr('O/b.opf','<package><manifest><item id="c" href="D/01.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>')
    out.writestr('O/D/01.xhtml','<p onclick="alert()">test</p><script>alert(1)</script><img src="../p.jpg"><img src="https://example.invalid/x"><iframe src="file:///"></iframe>')
    out.write('tools/1.jpg','O/p.jpg')

# Password is only for this local test document.
c=Canvas(str(root/'protected.pdf'),encrypt='sample-123')
c.drawString(50,740,'Protected text')
c.showPage()
c.save()
c=Canvas(str(root/'ranged.pdf'),pageCompression=0)
c.drawString(50,740,'First PDF page')
c.showPage()
for i in range(40):
    c.addLiteral('%'+('x'*32000))
    c.drawString(50,720,'Other page')
    c.showPage()
c.drawString(50,720,'Target phrase')
c.showPage()
c.save()
assert (root/'ranged.pdf').stat().st_size>1024*1024
with ZipFile(root/'letter.docx','w') as out:
    out.writestr('word/document.xml','<w:document xmlns:w="urn:w"><w:body><w:p><w:r><w:t>متن نامه</w:t></w:r></w:p></w:body></w:document>')
with ZipFile(root/'collection.zip','w') as out:
    out.writestr('parts/story.md','# باران\n\n**بهار** نزدیک است.')
    out.writestr('parts/book.fb2','<FictionBook><description><book-title>سفر</book-title></description><body><section><p>برگ‌ها در باد می‌رقصیدند.</p></section></body></FictionBook>')
    out.write(root/'letter.docx','letter.docx')
    out.writestr('ignore.exe','unsupported')
with ZipFile(root/'footnote.epub','w') as out:
    out.writestr('b.opf','<package><manifest><item id="c" href="01.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>')
    out.writestr('01.xhtml','<p>یادداشت<sup><a href="#fn1">۱</a></sup></p><aside id="fn1">متن پاورقی</aside>')
