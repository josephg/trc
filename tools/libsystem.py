#!/usr/bin/env python3
"""libsystem.py [SDK] > core/src/libsystem.txt : the names that libSystem gives a program for macOS on arm64, itself or by the libraries that it hands on, for undefined.rs.
SDK: a folder MacOSX.sdk (default: what `xcrun --show-sdk-path` says). Only names are taken, from its usr/lib/libSystem.tbd, which is a text; the names are without the `_` in front that C
puts there. Those that came with a later macOS than the oldest that we make programs for (11) are in it too: with rustc a program that names one is linked as well.
The first line says which SDK it was. Behind the path of a library follow its names, sorted: after libSystem comes libiconv, which every program with the crate libc is linked with. Each begins with a letter for how many characters of the name before it begins with, too: `A` for none, `B` for one."""
import re, subprocess, sys
MOST = 57  # up to `z`

def documents(text):
    """(name of the library, its text) for each in the file"""
    for part in re.split(r'^--- !tapi-tbd$', text, flags=re.M)[1:]:
        yield re.search(r"^install-name:\s*'([^']*)'", part, re.M)[1], part

def listed(text):
    """The entries of `[ a, 'b', .. ]`"""
    return [x.strip().strip("'\"") for x in text.replace('\n', ' ').split(',') if x.strip()]

def names(part):
    """What a library exports for this processor."""
    begin = re.search(r'^exports:$', part, re.M)
    if not begin: return
    exports = re.split(r'^[a-z].*:', part[begin.end():], maxsplit=1, flags=re.M)[0]
    for block in re.split(r'^  - ', exports, flags=re.M)[1:]:
        lists = {key: listed(value) for key, value in re.findall(r'([a-z-]+):\s*\[([^\]]*)\]', block)}
        if any(re.fullmatch(r'arm64[^-]*-macos', target) for target in lists['targets']):
            for key in lists.keys() & {'symbols', 'weak-symbols', 'thread-local-symbols'}: yield from lists[key]

def show(sdk, library):
    """Prints what `library` gives, which is described in the SDK, and what it hands on."""
    described, todo = {}, [library]
    while todo:
        # What it hands on may be in the same file or in one of its own.
        with open(f'{sdk}{todo.pop().removesuffix(".dylib")}.tbd') as f: here = dict(documents(f.read()))
        described.update(here)
        todo += {x for text in here.values() for x in re.findall(r"'(/usr/lib/[^']*\.dylib)'", text)} - described.keys() - set(todo)
    # `$ld$..` tells linkers something about old systems.
    found = sorted({n[1:] for text in described.values() for n in names(text) if n.startswith('_')}, key=str.encode)
    print(library)
    before = ''
    for name in found:
        same = next((i for i, (a, b) in enumerate(zip(before, name)) if a != b), min(len(before), len(name)))
        same = min(same, MOST)
        print(chr(ord('A') + same) + name[same:])
        before = name
    return set(found)

def main():
    sdk = sys.argv[1] if len(sys.argv) > 1 else subprocess.run(['xcrun', '--show-sdk-path'], capture_output=True, text=True, check=True).stdout.strip()
    version = subprocess.run(['plutil', '-extract', 'Version', 'raw', f'{sdk}/SDKSettings.plist'], capture_output=True, text=True, check=True).stdout.strip()
    print(f'macOS SDK {version}, arm64')
    found = show(sdk, '/usr/lib/libSystem.dylib')
    assert len(found) > 5000 and {'malloc', 'printf', '_tlv_bootstrap', '_Unwind_Resume', 'pthread_create'} <= found
    assert 'iconv_open' in show(sdk, '/usr/lib/libiconv.dylib')

if __name__ == '__main__': main()
