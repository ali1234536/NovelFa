"""Gather license texts for the Windows Cargo dependency tree."""
import os
from pathlib import Path
import subprocess

registry = Path(os.getenv('CARGO_HOME',Path.home()/'.cargo'))/'registry/src'
tree = subprocess.check_output(['cargo','tree','--locked','--offline','--target','x86_64-pc-windows-gnu','-e','normal,build','--prefix','none','--format','{p} | {l}'],text=True)
names = sorted(set(line.removesuffix(' (*)') for line in tree.splitlines() if not line.startswith('novelfa-')))
texts = {}
missing = []
for row in names:
    name,version = row.split()[:2]
    path = next(registry.glob('*/'+name+'-'+version[1:]))
    if 'LicenseRef-Slint' in row:
        continue
    found = False
    for file in sorted(path.iterdir()):
        if file.is_file() and file.name.lower().startswith(('license','licence','copying','notice','copyright')):
            data = file.read_text(errors='replace').strip()
            texts.setdefault(data,[]).append(f"{name} {version} / {file.name}")
            found = True
    if not found:
        missing.append(row)
with open('licenses/Rust.txt','w',encoding='utf-8') as out:
    out.write('NovelFa Native - Third-party Rust crates and build tools\nSlint is used under the Slint Royalty-free 2.0 license in Slint.md.\n\n')
    out.write('\n'.join(names)+'\n')
    for text, listed in texts.items():
        out.write('\n\n'+'\n'.join(listed)+'\n\n'+text+'\n')
print('No license text in crate root:', *missing, sep='\n')
