#!/usr/bin/env python3
"""Writes core/src/lib/std.z, the text of the real library that is in the compiler (see core/src/stdpack.rs).

    tools/stdpack.py COMPILER RUST [DOCS]

COMPILER  a derust that can compile the library from RUST; it tells which files are needed
RUST      a directory with library/, as the component rust-src has it, of the version that std.patch names
DOCS      share/doc/rust of the same version, for the notices (default: that of the rustc at hand)

Lines that are only a comment, or `#[doc = ".."]`, which is another way to write one, become empty, so that places in the library stay the same;
those that std.patch changes stay as they are. Notices are kept
whole, but apart: `derust --licenses` prints them.
"""
import argparse
import html
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import zlib
import rustversion  # rustc of the version that we follow

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUTPUT = ROOT / 'core/src/lib/std.z'
PATCH = ROOT / 'core/src/lib/std.patch'
TARGETS = ['aarch64-apple-darwin', 'x86_64-unknown-linux-gnu', 'x86_64-unknown-freebsd', 'wasm32-wasip1', 'wasm32-unknown-unknown']
LICENSE_FILE = re.compile(r'(LICENSE|COPYRIGHT|COPYING|NOTICE)([-_.].*)?$')
LEGAL_WORDS = re.compile(r'copyright|SPDX-|licen[sc]e|permission to use', re.IGNORECASE)
RAW_STRING = re.compile(r'(?:b|c)?r(#*)"')
DOC_LINE = re.compile(r'#!?\[doc = "(?:[^"\\\n]|\\.)*"\][ \t]*(?=\n)')
CHARACTER = re.compile(r"b?'(?:\\.[^']*|[^\\'])'", re.DOTALL)


# ---- which files ----

def needed_files(compiler, rust):
    """Crate -> (first file, all files), paths below library/."""
    crates = {}
    library = (rust / 'library').resolve()
    for target in TARGETS:
        with tempfile.TemporaryDirectory() as directory:
            list_file = pathlib.Path(directory) / 'files'
            environment = dict(os.environ, DERUST_CACHE=directory, STD_FILES=str(list_file))
            if subprocess.run([compiler, '--make-std', target, '--rust-src', rust], env=environment).returncode:
                sys.exit(f'stdpack.py: the library for {target} does not compile')
            for line in list_file.read_text().splitlines():
                name, is_root, path = line.split(' ', 2)
                if '/library/' not in path:
                    continue  # of `derust_macros` or `derust_tests`, which are ours
                path = path.rpartition('/library/')[2]
                if not (library / path).is_file():
                    sys.exit(f'{path} is not in {library}')
                root, files = crates.setdefault(name, (path, set()))
                files.add(path)
                if is_root == '1':
                    crates[name] = (path, files)
    return crates


# ---- the text ----

def patched_lines():
    """File -> numbers of the lines in which std.patch replaces something."""
    lines = {}
    for line in PATCH.read_text().splitlines():
        edit = re.match(r'(\d+) \d+ \d+( |$)', line)
        if line.startswith('= '):
            current = lines.setdefault(line[2:], set())
        elif edit:
            current.add(int(edit[1]))
    return lines


def blank_comments(text, keep):
    """Empties the lines that are only a comment, but not those within a string or a `/* */` or whose number is in `keep`."""
    output = []
    position = copied = 0
    fresh = True  # Has this line only blanks so far?
    while position < len(text):
        character = text[position]
        if character == '\n':
            fresh = True
            position += 1
        elif character in ' \t':
            position += 1
        elif text.startswith('//', position) or fresh and DOC_LINE.match(text, position):
            end = text.find('\n', position)
            end = len(text) if end < 0 else end
            if fresh and text.count('\n', 0, position) + 1 not in keep:
                line = text.rfind('\n', 0, position) + 1
                output.append(text[copied:line])
                copied = end
            position = end
        else:
            fresh = False
            position = skip_token(text, position)
    output.append(text[copied:])
    return ''.join(output)


def skip_token(text, position):
    """The end of what begins at `position`: a string, a character, a block comment, a word or a single character."""
    if text.startswith('/*', position):
        return skip_block_comment(text, position)
    raw = RAW_STRING.match(text, position)
    if raw:
        return text.index('"' + raw[1], raw.end()) + 1 + len(raw[1])
    if text[position] == '"':
        return skip_string(text, position)
    character = CHARACTER.match(text, position)
    if character:
        return character.end()
    if text[position].isalnum() or text[position] == '_':
        while text[position].isalnum() or text[position] == '_':
            position += 1
        return position
    return position + 1


def skip_string(text, position):
    position += 1
    while text[position] != '"':
        position += 2 if text[position] == '\\' else 1
    return position + 1


def skip_block_comment(text, position):
    depth = 0
    while True:
        if text.startswith('/*', position):
            depth += 1
            position += 2
        elif text.startswith('*/', position):
            depth -= 1
            position += 2
            if depth == 0:
                return position
        else:
            position += 1


# ---- the notices ----

def rust_statement(docs):
    """What Rust says about the licences of its library, without the list of crates, of which we have few."""
    page = (docs / 'COPYRIGHT-library.html').read_text()
    page = re.sub(r'<style.*?</style>', '', page, flags=re.DOTALL)
    text = html.unescape(re.sub(r'<[^>]+>', '', page))
    start, end = text.index('Short version for non-lawyers', text.index('In-tree files')), text.index('Out-of-tree dependencies', text.index('The following licenses cover'))
    return re.sub(r'\n\s*\n+', '\n\n', text[start:end]).strip()


def license_files(library, files):
    """The licence files in the directories that the needed files are in, up to library/."""
    directories = set()
    for path in files:
        directories.update(pathlib.PurePath(path).parents)
    for directory in sorted(directories):
        for entry in sorted((library / directory).iterdir()):
            if entry.is_file() and LICENSE_FILE.match(entry.name):
                yield entry.relative_to(library), entry.read_text()


def legal_comments(text):
    """Blocks of `//` lines or a `/* */` that speak of a copyright or a licence."""
    blocks = re.findall(r'(?:^[ \t]*//.*\n)+', text, re.MULTILINE) + re.findall(r'/\*.*?\*/', text, re.DOTALL)
    for block in blocks:
        if LEGAL_WORDS.search(block):
            yield block.strip()


def notices(library, docs, files):
    texts = {}  # text -> where it stands
    for name in 'MIT', 'Apache-2.0', 'LLVM-exception', 'Unicode-3.0':
        texts.setdefault((docs / f'licenses/{name}.txt').read_text().strip(), []).append(f'Rust, licence {name}')
    for path, text in license_files(library, files):
        texts.setdefault(text.strip(), []).append(str(path))
    for path in sorted(files):
        for block in legal_comments((library / path).read_text()):
            texts.setdefault(block, []).append(str(path))
    parts = [rust_statement(docs)]
    parts += ['==== ' + '\n==== '.join(where) + '\n\n' + text for text, where in texts.items()]
    return '\n\n'.join(parts) + '\n'


# ---- the file ----

def deflate(data):
    packer = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return packer.compress(data) + packer.flush()


def crate_stream(library, files):
    stream = b''
    keep = patched_lines()
    for path in sorted(files):
        text = blank_comments((library / path).read_text(), keep.get(path, ())).encode()
        stream += f'{path} {len(text)}\n'.encode() + text
    return stream


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('compiler')
    parser.add_argument('rust', type=pathlib.Path)
    parser.add_argument('docs', type=pathlib.Path, nargs='?')
    arguments = parser.parse_args()
    docs = arguments.docs
    if not docs:
        sysroot = subprocess.run(['rustc', '--print', 'sysroot'], capture_output=True, text=True, check=True).stdout.strip()
        docs = pathlib.Path(sysroot) / 'share/doc/rust'
    library = arguments.rust / 'library'
    crates = needed_files(os.path.abspath(arguments.compiler), arguments.rust)
    everything = set().union(*(files for _, files in crates.values()))
    streams = [(name, root, crate_stream(library, files)) for name, (root, files) in crates.items()]
    streams.append(('notices', '-', notices(library, docs, everything).encode()))
    index, packed = '', b''
    for name, root, stream in streams:
        small = deflate(stream)
        index += f'{name} {root} {len(small)} {len(stream)}\n'
        packed += small
    OUTPUT.write_bytes(index.encode() + b'\n' + packed)
    print(index + f'{len(everything)} files, {OUTPUT.stat().st_size / 1e6:.2f} MB in {OUTPUT}')


if __name__ == '__main__':
    main()
