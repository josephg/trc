#!/usr/bin/env python3
"""onefile.py LIST OUT.rs [PARTS] : the files of LIST as one file, or as PARTS files of equal size named by OUT.rs, to compare with many small files."""
import re, sys
l = [re.sub(r'(?m)^(\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+)\s*;', r'\1 {}', open(p).read()) for p in open(sys.argv[1]).read().split()]
l = [re.sub(r'(?m)^#!\[(?!\[)', '#![', x) + '\n' for x in l]
n = int(sys.argv[3]) if len(sys.argv) > 3 else 1
if n == 1: open(sys.argv[2], 'w').write(''.join(l)); sys.exit()
tot = sum(map(len, l)); parts = [[]]; size = 0
for x in l:
    if size > tot / n and len(parts) < n: parts.append([]); size = 0
    parts[-1].append(x); size += len(x)
d = sys.argv[2][:-3]; import os; os.makedirs(d, exist_ok=True)
for i, p in enumerate(parts): open(f'{d}/p{i}.rs', 'w').write(''.join(p))
open(sys.argv[2], 'w').write(''.join(f'mod p{i};\n' for i in range(len(parts)))) if False else open(f'{d}/lib.rs', 'w').write(''.join(f'mod p{i};\n' for i in range(len(parts))))
