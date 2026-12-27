#!/usr/bin/env python3
"""cutfile.py FILE.rs OUTDIR [LINES] : moves every `mod x { .. }` that starts in column 0, also within others, into a file of its own (x.rs, every fourth
x/mod.rs), as the programs of tools/gen have them: about 15 KB each. For measuring; tools/filefuzz.py is for testing. OUTDIR must not exist yet.
With LINES a module with fewer stays in the file of the one around it, so that files get about as long as people write them.
Prints the number of files and their sizes. A program without `line!` and the like compiles to the same bytes as FILE."""
import os, re, sys
src, out = sys.argv[1:3]
least = int(sys.argv[3]) if len(sys.argv) > 3 else 0
os.makedirs(out)
sizes = []
def put(path, l):
    p = os.path.join(out, path); os.makedirs(os.path.dirname(p), exist_ok=True)
    t = '\n'.join(l) + '\n'; open(p, 'w').write(t); sizes.append(len(t))
# What is open: (name of the module or None for another item, its lines).
st, n = [('', [])], 0
for l in open(src).read().split('\n'):
    if l[:1] == '}':
        name, body = st.pop() if st[-1][0] is None or len(st) > 1 else sys.exit('unexpected `}`')
        if name is None: st[-1][1].extend(body + [l]); continue
        if len(body) < least: st[-1][1][-1] = st[-1][1][-1][:-1] + ' {'; st[-1][1].extend(body + [l]); continue
        n += 1; d = '/'.join(x[0] for x in st[1:])
        put(os.path.join(d, name + ('/mod.rs' if n % 4 == 0 else '.rs')), body); continue
    m = re.match(r'(pub(\([a-z]+\))? )?mod (\w+) \{$', l)
    if m: st[-1][1].append(l[:-2] + ';'); st.append((m[3], []))
    elif l[:1] not in ('', ' ', '/') and l.rstrip().endswith('{'): st.append((None, [l]))
    else: st[-1][1].append(l)
if len(st) != 1: sys.exit('something is left open')
put('main.rs', st[0][1][:-1] if st[0][1][-1] == '' else st[0][1])
sizes.sort(); print(len(sizes), 'files,', sum(sizes), 'bytes; middle', sizes[len(sizes) // 2], 'smallest', sizes[0], 'largest', sizes[-1])
