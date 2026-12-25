#!/usr/bin/env python3
"""atttest.py CARGO-TEST-BINARY PROGRAM..: our reading of AT&T syntax (core/src/asm_att.rs) against that of `as`.

Takes each different instruction that objdump finds in the programs (x86-64 Linux), assembles it both ways and compares the
bytes. Some instructions have two encodings with the same meaning (`xchg`, `vmovapd` between registers): these show too."""
import os, re, subprocess, sys, tempfile

# Jumps and calls have addresses in them, and objdump writes some names that `as` does not take.
SKIP = re.compile(r'(j|call|bnd|data16|cs |nop[wl]|loop|xbegin|\(bad\)|addr32|rex)|.*%fs|.*\(%rip\)')


def output(*command, **options):
    return subprocess.run(command, capture_output=True, text=True, **options).stdout


def instructions(programs):
    found = set()
    for program in programs:
        for line in output('objdump', '-d', '--no-show-raw-insn', program).splitlines():
            if m := re.match(r'\s+[0-9a-f]+:\s+(\S.*)', line):
                text = re.sub(r'\s*(#|<).*', '', m[1]).strip()
                if not SKIP.match(text):
                    found.add(text)
    return sorted(found)


def by_as(lines, folder):
    """The bytes of each line, as hex."""
    source, obj, code = folder + '/a.s', folder + '/a.o', folder + '/a.bin'
    with open(source, 'w') as f:
        f.write(''.join(f'm{i}: {line}\n' for i, line in enumerate(lines)) + f'm{len(lines)}:\n')
    subprocess.run(['as', source, '-o', obj], check=True)
    subprocess.run(['objcopy', '-O', 'binary', '-j', '.text', obj, code], check=True)
    at = {int(m[2]): int(m[1], 16) for m in re.finditer(r'^(\w+) t m(\d+)$', output('nm', obj), re.M)}
    with open(code, 'rb') as f:
        data = f.read()
    return [data[at[i]:at[i + 1]].hex() for i in range(len(lines))]


def by_us(exe, lines, folder):
    with open(folder + '/in', 'w') as f:
        f.write('\n'.join(lines))
    env = {**os.environ, 'ASM_IN': folder + '/in', 'ASM_TARGET': 'x86_64-unknown-linux-gnu', 'ASM_ATT': '1'}
    found = output(exe, 'asm::tests::table', '--nocapture', env=env)
    return re.findall(r'= (.*?) \| (.*)', found)


def main():
    exe, programs = sys.argv[1], sys.argv[2:]
    lines = instructions(programs)
    unknown, differ = {}, 0
    with tempfile.TemporaryDirectory() as folder:
        for (ours, line), want in zip(by_us(exe, lines, folder), by_as(lines, folder), strict=True):
            if ours.startswith('error'):
                unknown.setdefault(line.split()[0], line)
            elif ours != want:
                differ += 1
                print(f'{line}: {ours}, not {want}')
    print(f'{len(lines)} instructions, {differ} differ; {len(unknown)} names that we do not know: {" ".join(sorted(unknown))}')


main()
