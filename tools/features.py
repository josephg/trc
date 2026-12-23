#!/usr/bin/env python3
"""tools/features.py [RUST..] : writes core/src/langfeatures.txt, the names that `#![feature(..)]` may have, from checkouts of rustc or rust-src (default: ~/3rdparty/rust and the installed rust-src).
Several, since the compiler and the library may be of different versions. `-NAME`: was removed. Run it with a new version of rustc."""
import os, re, subprocess, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
rust = sys.argv[1:] or [os.path.expanduser('~/3rdparty/rust'), subprocess.run(['rustc', '--print', 'sysroot'], capture_output=True, text=True, check=True).stdout.strip() + '/lib/rustlib/src/rust']
ok, gone = set(), set()
for r in rust:
    for n, to in ('unstable', ok), ('accepted', ok), ('removed', gone):
        f = f'{r}/compiler/rustc_feature/src/{n}.rs'
        if os.path.exists(f): to |= set(re.findall(r'^    \((?:accepted|active|unstable|incomplete|internal|removed|stable_removed)?,?\s*(\w+),', open(f).read(), re.M))
    for d, _, l in os.walk(f'{r}/library'):
        if re.search(r'/library/(vendor|backtrace|stdarch/(?!crates/core_arch/src)|compiler-builtins|alloctests|coretests)(/|$)', d + '/'): continue
        for f in l:
            if f.endswith('.rs'): ok |= set(re.findall(r'\bfeature\s*=\s*"(\w+)"\s*[,)]', open(f'{d}/{f}', encoding='utf-8').read()))
gone -= ok
open(f'{root}/core/src/langfeatures.txt', 'w').write('\n'.join(sorted(ok) + ['-' + x for x in sorted(gone)]) + '\n')
print(len(ok), 'and removed', len(gone))
