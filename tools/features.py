#!/usr/bin/env python3
"""features.py [VERSION] : names that rustc knows, from its source, which is read from the history of the checkout.

VERSION is a tag or commit (default: that of tools/rusttests.py). Writes two files; run it with a new version of rustc:

    core/src/features.txt   what `#![feature(..)]` may name; `-NAME`: it was removed
    core/src/langitems.txt  what `#[lang = ".."]` may name, with what it is and how many generic parameters
                            it must have (`1+`: at least one); without that if only the library has it
"""
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile

import rusttests

ROOT = pathlib.Path(__file__).resolve().parent.parent
GATES = "compiler/rustc_feature/src"
LANG_ITEMS = "compiler/rustc_attr_ir/src/lang_items.rs"
SYMBOLS = "compiler/rustc_span/src/symbol.rs"
# These are not what a program sees of the library.
NOT_LIBRARY = re.compile(r"/library/(vendor|backtrace|stdarch/(?!crates/core_arch/src)|compiler-builtins|alloctests|coretests)/")


def extract(version, folder):
    command = ["git", "-C", rusttests.checkout(version), "archive", version, GATES, LANG_ITEMS, SYMBOLS, "library"]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as archive:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as files:
            files.extractall(folder, filter="tar")
    if archive.returncode:
        sys.exit(f"features.py: git archive of {version} failed")


def library_texts(rust):
    for path in sorted((rust / "library").rglob("*.rs")):
        if path.is_file():
            yield path, path.read_text(encoding="utf-8")


def gates(rust, name):
    kinds = "accepted|active|unstable|incomplete|internal|removed|stable_removed"
    text = (rust / GATES / f"{name}.rs").read_text()
    return set(re.findall(rf"^    \((?:{kinds})?,?\s*(\w+),", text, re.M))


def features(rust):
    known = gates(rust, "unstable") | gates(rust, "accepted")
    for path, text in library_texts(rust):
        if not NOT_LIBRARY.search(str(path)):
            known |= set(re.findall(r'\bfeature\s*=\s*"(\w+)"\s*[,)]', text))
    removed = gates(rust, "removed") - known
    return sorted(known) + ["-" + name for name in sorted(removed)]


def lang_items(rust):
    text = (rust / LANG_ITEMS).read_text()
    table = text[text.index("language_item_table! {"):]
    # `kw::Fn` is "fn" and `sym::Fn` is "Fn".
    keywords, _, others = (rust / SYMBOLS).read_text().partition("\n    Symbols {")
    texts = {kind: dict(re.findall(r'^\s+(\w+):\s+"([^"]*)",', part, re.M)) for kind, part in (("kw", keywords), ("sym", others))}
    row = r"^\s+\w+,\s+(sym|kw)::(?:r#)?(\w+),\s+\w+,\s+Target::(\w+).*?GenericRequirement::(\w+)(?:\((\d+)\))?;"
    items = {}
    for kind, name, target, how, count in re.findall(row, table, re.M):
        items[texts[kind].get(name, name)] = f"{target} {count}{'+' if how == 'Minimum' else ''}".strip()
    for _, text in library_texts(rust):
        for name in re.findall(r'\blang\s*=\s*"(\w+)"\s*[],)]', text):
            items.setdefault(name, "")
    return [f"{name} {what}".strip() for name, what in sorted(items.items())]


def write(name, lines):
    (ROOT / "core/src" / name).write_text("\n".join(lines) + "\n")
    print(f"{name}: {len(lines)}")


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else rusttests.VERSION
    with tempfile.TemporaryDirectory() as folder:
        extract(version, folder)
        write("features.txt", features(pathlib.Path(folder)))
        write("langitems.txt", lang_items(pathlib.Path(folder)))


if __name__ == "__main__":
    main()
