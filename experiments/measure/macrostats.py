#!/usr/bin/env python3
"""macrostats.py DIR.. : how much code macros make, from rustc's own statistics.
Each DIR holds, per crate of a build, CRATE.stats (what rustc prints with -Zmacro-stats) and CRATE.size (lines, bytes and code
lines of the output of -Zunpretty=expanded), made with a RUSTC_WRAPPER that also runs, with RUSTC_BOOTSTRAP=1,
  rustc "$@" -Zmacro-stats 2> DIR/$CRATE.stats
  rustc "$@" -Zunpretty=expanded | awk '{n++; b+=length($0)+1; if ($0 !~ /^ *(\\/\\/.*)?$/) c++} END {print n, b, c}' > DIR/$CRATE.size
A macro that calls others counts with its own output, and so do they: shares are upper bounds."""
import collections, glob, os, re, sys
FORMAT = set('format write writeln print println eprint eprintln format_args trace debug info warn error event span'.split())
ASSERT = set('assert assert_eq assert_ne debug_assert debug_assert_eq debug_assert_ne panic unreachable todo unimplemented'.split())
shares = collections.defaultdict(list); total = collections.Counter(); kinds = collections.defaultdict(collections.Counter); names = collections.defaultdict(collections.Counter)
print(f'{"crate":26}{"kloc":>7}{"MB":>7} | share of bytes: derive  other attributes  calls')
for d in sys.argv[1:]:
    for f in sorted(glob.glob(d + '/*.stats')):
        crate = os.path.basename(f)[:-6]
        size = open(f[:-6] + '.size').read().split()
        if len(size) < 3: print(f'{crate}: no size'); continue
        n, b, c = map(int, size); own = collections.Counter()
        # A long name has a line of its own.
        text = re.sub(r'(macro-stats [^\s=-]\S{24,}) *\nmacro-stats ', r'\1 ', open(f, errors='replace').read())
        for l in text.split('\n'):
            m = re.match(r'macro-stats (\S+)\s+([\d_]+)\s+([\d_]+)\s+[\d_.]+\s+([\d_]+)', l)
            if not m or m[1] == '...': continue
            uses, lines, by = (int(x.replace('_', '')) for x in m.group(2, 3, 4)); name = m[1]
            if name.startswith('#[derive'): k = 'derive'
            elif name.startswith('#'): k = 'other attributes'
            else:
                x = name.rstrip('!').split('::')[-1]
                k = 'calls'
                s = 'format, log' if x in FORMAT else 'assert, panic' if x in ASSERT else x if x in ('matches', 'vec', 'concat', 'stringify') else 'other calls'
                for t, v in (('uses', uses), ('lines', lines), ('bytes', by)): kinds[s][t] += v
            for t, v in (('uses', uses), ('lines', lines), ('bytes', by)): kinds[k][t] += v; names[name][t] += v
            own[k] += by
        total['lines'] += c; total['bytes'] += b
        for k in ('derive', 'calls'): shares[k].append(100 * own[k] / b)
        for k in own: total[k] += own[k]
        print(f'{crate:26}{c/1000:7.1f}{b/1e6:7.2f} | {100*own["derive"]/b:21.1f}%{100*own["other attributes"]/b:17.1f}%{100*own["calls"]/b:6.1f}%')
print(f'all: {total["lines"]/1000:.1f} k code lines after expansion, {total["bytes"]/1e6:.1f} MB')
for k, v in sorted(kinds.items(), key=lambda x: -x[1]['bytes']):
    print(f'  {k:20} uses {v["uses"]:7}  lines per use {v["lines"]/v["uses"]:7.1f}  bytes per use {v["bytes"]/v["uses"]:7.0f}  share of bytes {100*v["bytes"]/total["bytes"]:5.1f}%')
print('median crate:', ', '.join(f'{k} {sorted(v)[len(v)//2]:.1f}%' for k, v in shares.items()))
print('most output:', ', '.join(f'{k} {v["bytes"]/1e3:.0f} kB in {v["uses"]}' for k, v in sorted(names.items(), key=lambda x: -x[1]['bytes'])[:25]))
