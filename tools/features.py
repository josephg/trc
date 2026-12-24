#!/usr/bin/env python3
"""tools/features.py [RUST..] : writes core/src/features.txt, the names that `#![feature(..)]` may have, from checkouts of rustc or rust-src (default: ~/3rdparty/rust and the installed rust-src).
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
open(f'{root}/core/src/features.txt', 'w').write('\n'.join(sorted(ok) + ['-' + x for x in sorted(gone)]) + '\n')
print(len(ok), 'and removed', len(gone))
# core/src/langitems.txt: what `#[lang = ".."]` may name, with what it is and how many generic parameters it must have (`1+`: at least one); of the library alone without that.
names = {}
for r in rust:
    f = f'{r}/compiler/rustc_attr_ir/src/lang_items.rs'
    if os.path.exists(f):
        s = open(f).read(); s = s[s.index('language_item_table! {'):]
        text = dict(re.findall(r'^\s+(\w+): "([^"]*)",', open(f'{r}/compiler/rustc_span/src/symbol.rs').read(), re.M))
        row = r'^\s+\w+,\s+(?:sym|kw)::(?:r#)?(\w+),\s+\w+,\s+Target::(\w+).*?GenericRequirement::(\w+)(?:\((\d+)\))?;'
        for n, t, how, count in re.findall(row, s, re.M):
            names.setdefault(text.get(n, n), ' '.join([t, count + '+' * (how == 'Minimum')]).strip())
    for d, _, l in os.walk(f'{r}/library'):
        for f in l:
            if f.endswith('.rs'):
                for n in re.findall(r'\blang\s*=\s*"(\w+)"\s*[],)]', open(f'{d}/{f}', encoding='utf-8').read()): names.setdefault(n, '')
open(f'{root}/core/src/langitems.txt', 'w').write('\n'.join(f'{n} {t}'.strip() for n, t in sorted(names.items())) + '\n')
print(len(names), 'lang items')
