#!/usr/bin/env python3
"""Goes to a new version of Rust: library, features and tests. Call it again until it has nothing left to say.

    tools/newrust.py VERSION             does what is left to do, step by step; stops with what a person has to do
    tools/newrust.py VERSION --ui        tests/ui on the test machine with the tests of both versions and the compiler
                                         of HEAD, and what differs, by name; with --here on this machine, with
                                         the compiler that is built in core/target/release
    tools/newrust.py --compare OLD NEW FILE FILE   the same from two results that are there (upstream.py --json)

The steps:
  toolchain  rustc VERSION with rust-src must be installed; that is for a person
  source     a checkout that has VERSION, or a clone of it alone in target/rust-VERSION.git (50 MB)
  news       docs/rust/VERSION.md: notes of the release to tick off, features and tests that are new. It is not written again
  patch      core/src/lib/std.patch moves to the new text; what does not fit is shown, and in target/newrust/VERSION/misfits.txt.
             Its first line says from then on which version derust is
  tables     core/src/features.txt, langitems.txt and intrinsics.txt, by tools/features.py
  library    core/src/lib/std.z, by tools/stdpack.py: the compiler has to take the new library for that
  llvm       names of LLVM's that core::arch did not call before and that the compiler has no code for: programs that reach one are rejected
  program    a program with the new library runs
  own tests  what the new rustc says of our own tests: it may reject programs that the old one took, or the other way round (tools/owntests.py)
"""
import argparse
import collections
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import zlib

import owntests
import rusttests
import rustversion
import stdpack

ROOT = pathlib.Path(__file__).resolve().parent.parent
PATCH = rustversion.PATCH
PACKED = ROOT / "core/src/lib/std.z"
COMPILER = ROOT / "core/target/release/derust"
GITHUB = "https://github.com/rust-lang/rust"
TARGETS = [t for t in stdpack.TARGETS if "freebsd" not in t]
BORING_NOTES = {"Rustdoc", "Internal Changes", "Platform Support"}
MOST_SHOWN = 400


def stop(text):
    sys.exit(f"\nNEXT: {text}")


def output(*command, **more):
    return subprocess.run([str(c) for c in command], stdout=subprocess.PIPE, text=True, check=True, **more).stdout


def step(name, what):
    print(f"{name:10} {what}", flush=True)


def work_folder(version):
    folder = ROOT / "target/newrust" / version
    folder.mkdir(parents=True, exist_ok=True)
    return folder


# ---- toolchain and source ----

def rust_source(version):
    """The component rust-src of that toolchain."""
    folder = rustversion.toolchain(version)
    source = folder and folder / "lib/rustlib/src/rust"
    if not source or not (source / "library/vendor").is_dir():
        stop(f"with the consent of the user, here and on the test machine (defaults stay as they are):\n"
             f"  rustup toolchain install {version} --profile minimal -c rust-src -t {','.join(TARGETS)}")
    step("toolchain", folder.name)
    return source


def clone(version):
    if not rusttests.find_checkout(version):
        folder = rusttests.own_clone(version)
        print(f"clones {GITHUB} at {version} into {folder}", flush=True)
        command = ["git", "-c", "advice.detachedHead=false", "clone", "-q", "--bare", "--depth", "1", "--branch", version, GITHUB, folder]
        if subprocess.run(command, env=dict(os.environ, GIT_TERMINAL_PROMPT="0")).returncode:
            stop(f"no clone of {version}: is it out, is there a network?")
    step("source", rusttests.checkout(version))


def show(version, path):
    """A file of rustc's source."""
    return output("git", "-C", rusttests.checkout(version), "show", f"{version}:{path}")


# ---- news ----

def release_notes(text, old, new):
    """[(version, section, note)] of the versions after `old` up to `new`."""
    notes, version, section = [], None, None
    for block in re.split(r"\n(?=[-*] |Version |<a id=|\n)", text):
        heading = re.match(r"\n*Version (\S+) ", block)
        title = re.search(r"^(\w[^\n]*)\n-{3,}", block, re.M)
        if heading:
            version, section = heading[1], None
        elif title:
            section = title[1]
        if number(version) <= number(old):
            break
        note = re.match(r"\n*[-*] (.*)", block, re.S)
        if note and number(version) <= number(new) and section not in BORING_NOTES:
            notes.append((version, section or "Fixes", shorter(note[1])))
    return notes


def number(version):
    return tuple(int(x) for x in version.split(".")) if version else (1 << 30,)


def shorter(note):
    """On one line, `text (#123)` in place of a link to a pull request, and only the text of other links."""
    note = " ".join(note.split())
    note = re.sub(r"\[((?:[^\[\]]|\[[^\]]*\])*)\]\(https://github.com/rust-lang/rust/(?:pull|issues)/(\d+)/?\)", r"\1 (#\2)", note)
    return re.sub(r"\[((?:[^\[\]]|\[[^\]]*\])*)\]\(https?://(?:[^()]|\([^)]*\))*\)", r"\1", note)


def gates(version, name):
    """Names of the features in one of rustc_feature's lists."""
    text = show(version, f"compiler/rustc_feature/src/{name}.rs")
    return set(re.findall(r"^    \((?:\w+)?,?\s*(\w+),", text, re.M))


def stable_in_library(source, old):
    """{feature: number of places} of what became stable after `old`, `const NAME` for what became const."""
    found = collections.Counter()
    pattern = re.compile(r'\brustc_(const_)?stable\(\s*feature = "(\w+)",\s*since = "([\d.]+)"|\bstable\(\s*feature = "(\w+)",\s*since = "([\d.]+)"')
    for path in (source / "library").rglob("*.rs"):
        if "/vendor/" in str(path) or not path.is_file():
            continue
        for const, const_name, const_since, name, since in pattern.findall(path.read_text()):
            if number(since or const_since) > number(old):
                found[f"const {const_name}" if const_name else name] += 1
    return found


def tests(version):
    """{path below tests/ui: hash of the content}"""
    listing = output("git", "-C", rusttests.checkout(version), "ls-tree", "-r", f"{version}:tests/ui")
    return {path: line.split()[2] for line, path in (l.split("\t", 1) for l in listing.splitlines())}


class TestChanges:
    def __init__(self, old, new):
        self.old, self.new = tests(old), tests(new)
        gone = {h: p for p, h in self.old.items() if p not in self.new}
        self.moved = {p: gone[h] for p, h in self.new.items() if p not in self.old and h in gone and p.endswith(".rs")}
        self.added = self.programs(self.new.keys() - self.old.keys() - self.moved.keys())
        self.removed = self.programs(self.old.keys() - self.new.keys() - set(self.moved.values()))
        self.changed = self.programs(p for p in self.new.keys() & self.old.keys() if self.new[p] != self.old[p])

    @staticmethod
    def programs(paths):
        return sorted(p for p in paths if p.endswith(".rs"))

    def summary(self):
        return f"{len(self.added)} added, {len(self.removed)} removed, {len(self.changed)} changed, {len(self.moved)} moved"


def write_news(old, new, source):
    page = ROOT / f"docs/rust/{new}.md"
    if page.exists():
        step("news", page)
        return
    changes = TestChanges(old, new)
    lists = work_folder(new) / "tests.txt"
    lists.write_text("".join(f"{what} {p}\n" for what in ("added", "removed", "changed") for p in getattr(changes, what)))
    lines = [f"# Rust {new} against {old}", "", "From tools/newrust.py; ticked and noted by hand. `[x]`: right here, or nothing for us to do.", ""]
    lines += ["## Notes of the release", ""]
    at = None
    for version, section, note in release_notes(show(new, "RELEASES.md"), old, new):
        if (version, section) != at:
            at = version, section
            lines += ["", f"### {version}, {section}", ""]
        lines.append(f"- [ ] {note}")
    lines += ["", "## Features of the language", ""]
    for title, names in language_features(old, new):
        lines.append(f"- {title}: {', '.join(f'`{n}`' for n in names) or 'none'}")
    lines += ["", "## Features of the library that became stable, with the number of places", ""]
    lines.append(", ".join(f"`{n}` {count}" for n, count in sorted(stable_in_library(source, old).items())) or "none")
    lines += ["", "## tests/ui", "", f"Files: {changes.summary()} (names: `tools/newrust.py {new}` writes them to target/newrust/{new}/tests.txt)."]
    page.parent.mkdir(exist_ok=True)
    page.write_text(re.sub(r"\n{3,}", "\n\n", "\n".join(lines)) + "\n")
    step("news", f"{page}: new, to be ticked off")


def attributes(version):
    return set(re.findall(r"sym::(\w+)", show(version, "compiler/rustc_feature/src/builtin_attrs.rs")))


def language_features(old, new):
    accepted, unstable = (gates(old, "accepted"), gates(new, "accepted")), (gates(old, "unstable"), gates(new, "unstable"))
    return [
        ("became stable", sorted(accepted[1] - accepted[0])),
        ("new, unstable", sorted(unstable[1] - unstable[0])),
        ("gone", sorted(unstable[0] - unstable[1] - accepted[1])),
        ("new names of attributes, or their gates", sorted(attributes(new) - attributes(old))),
    ]


# ---- std.patch ----

def packed_texts():
    """{path below library/: text} of std.z, which has the lines of the original, those with only a comment empty."""
    data = PACKED.read_bytes()
    index, _, streams = data.partition(b"\n\n")
    texts, at = {}, 0
    for line in index.decode().splitlines():
        name, _, size, _ = line.split(" ")
        if name != "notices":
            texts.update(files_of(zlib.decompress(streams[at:at + int(size)], -15)))
        at += int(size)
    return texts


def files_of(stream):
    at = 0
    while at < len(stream):
        end = stream.index(b"\n", at)
        path, size = stream[at:end].decode().split(" ")
        yield path, stream[end + 1:end + 1 + int(size)].decode()
        at = end + 1 + int(size)


def new_place(path, library):
    """Where a file is in the new library: folders of vendored crates have a version in their name."""
    crate = re.match(r"vendor/(.+?)-\d[^/]*/(.*)", path)
    if not crate:
        return path if (library / path).is_file() else None
    found = [p for p in library.glob(f"vendor/{crate[1]}-[0-9]*/{crate[2]}")]
    return str(found[0].relative_to(library)) if len(found) == 1 else None


def line_map(old, new):
    """{line in `old`: the same line in `new`}, for two lists of lines."""
    with tempfile.TemporaryDirectory() as folder:
        files = [pathlib.Path(folder) / n for n in ("old", "new")]
        for file, lines in zip(files, (old, new)):
            file.write_text("\n".join(lines) + "\n")
        command = ["git", "diff", "--no-index", "--no-color", "--no-ext-diff", "-U0", *map(str, files)]
        diff = subprocess.run(command, stdout=subprocess.PIPE, text=True, cwd=folder).stdout
    places, line, shift = {}, 1, 0
    for a, b, c, d in re.findall(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", diff, re.M):
        removed, added = int(b or 1), int(d or 1)
        start = int(a) + (removed == 0)  # `-N,0`: after line N
        places.update((n, n + shift) for n in range(line, start))
        line, shift = start + removed, shift + added - removed
    places.update((n, n + shift) for n in range(line, len(old) + 1))
    return places


def moved_piece(piece, places, new):
    """(pieces for the new text, numbers of new lines that a person has to look at or None if all is well)"""
    if piece.startswith("+"):
        return [piece], None
    where, _, rest = piece.partition(" ")
    first, _, last = where.partition("-")
    if not last:
        return ([f"{places[int(first)]} {rest}"], None) if int(first) in places else ([], [])
    return moved_range(range(int(first), int(last) + 1), places, new)


def moved_range(lines, places, new):
    """What is still there of these lines is blank again. What is new between them may have to be."""
    there = [places[n] for n in lines if n in places]
    if not there:
        return [], []
    between = set(range(there[0], there[-1] + 1)) - set(there)
    foreign = sorted(n for n in between if new[n - 1].strip())
    runs, start = [], there[0]
    for n in range(there[0], there[-1] + 1):
        if n + 1 in foreign or n == there[-1]:
            runs += [f"{start}-{n}"] if start <= n and n not in foreign else []
        if n in foreign:
            start = n + 1
    return runs, foreign or None


def explain(path, piece, old, new, foreign):
    """For a person: the piece, the lines of the old text that it was for, and those that are new between them."""
    first, last = re.match(r"(\d+)(?:-(\d+))?", piece).groups()
    was = [f"    was: {l[:200]}" for l in old[int(first) - 1:int(last or first)] if l.strip()]
    now = [f"    now, line {n}: {new[n - 1][:200]}" for n in foreign]
    return "\n".join([f"= {path}", piece, *(now or was)[:12]])


class Mover:
    """Takes pieces of std.patch from the old library to the new one."""

    def __init__(self, library):
        self.library, self.texts, self.known = library, packed_texts(), {}

    def file(self, path):
        """(new path or None, map of the lines, old lines, new lines)"""
        if path not in self.known:
            place = new_place(path, self.library)
            old = stdpack.blank_comments(self.texts[path], ()).split("\n")
            new = stdpack.blank_comments((self.library / place).read_text(), ()).split("\n") if place else []
            self.known[path] = place, line_map(old, new) if place else {}, old, new
        return self.known[path]

    def move(self, text):
        """(the new pieces, those that do not fit). Pieces for a file that the compiler never reads (it is not in std.z) go."""
        moved, misfits, path = [], [], None
        for line in text.splitlines()[1:]:
            if line.startswith("? "):
                moved.append(line)
            elif line.startswith("= "):
                path = line[2:]
                if path in self.texts:
                    moved.append(f"= {self.file(path)[0] or path}")
            elif path in self.texts:
                place, places, old, new = self.file(path)
                pieces, foreign = moved_piece(line, places, new)
                moved += pieces
                if foreign is not None:
                    misfits.append(explain(place or f"{path}, which is gone", line, old, new, foreign))
        return without_empty_files(moved), misfits


def without_empty_files(lines):
    return [l for l, following in zip(lines, [*lines[1:], "= "]) if not (l.startswith("= ") and following.startswith(("= ", "? ")))]


def commit_of(version):
    return re.search(r"commit-hash: (\w+)", output("rustc", f"+{version}", "-vV"))[1]


def move_patch(version, source):
    lines, misfits = Mover(source / "library").move(PATCH.read_text())
    total = output(COMPILER, "--rust-src", source, "--print", "std-sum").strip()
    PATCH.write_text("\n".join([f"rust {version} {commit_of(version)} {total}", *lines]) + "\n")
    step("patch", f"{sum(l[0] not in '?=' for l in lines)} pieces fit, {len(misfits)} do not")
    if misfits:
        report = work_folder(version) / "misfits.txt"
        report.write_text("\n\n".join(misfits) + "\n")
        print("\n\n".join(misfits[:20]) + ("\n\n.." if len(misfits) > 20 else ""))
        stop(f"look at each of these in the new text, whether it is still needed; put those that are into {PATCH}\n"
             f"with their new lines (form: core/src/realstd.rs). All: {report}. Then call this again.")


# ---- tables, library, program ----

def build():
    done = subprocess.run(["cargo", "build", "--release", "--offline"], cwd=ROOT / "core", stderr=subprocess.PIPE, text=True)
    if done.returncode:
        print(done.stderr[-3000:])
        stop("the compiler does not compile")


def new_intrinsics():
    """The names in intrinsics.txt that are not in that of HEAD, and that no file of ours has."""
    names = lambda text: {name for line in text.splitlines() for name in line.split()[1:]}
    before = names(output("git", "-C", ROOT, "show", "HEAD:core/src/intrinsics.txt"))
    ours = [ROOT / "core/src" / file for file in ("lib/intrins.rs", "lib/simd.rs", "builtin.rs")]
    known = set(re.findall(r"\w+", "".join(file.read_text() for file in ours)))
    return sorted(names((ROOT / "core/src/intrinsics.txt").read_text()) - before - known)


def make_tables(version):
    print(output(sys.executable, ROOT / "tools/features.py", version).strip())
    print(output(sys.executable, ROOT / "tools/knowncfgs.py", version).strip())
    changed = output("git", "-C", ROOT, "diff", "--stat", "HEAD", "--", "core/src/features.txt", "core/src/langitems.txt", "core/src/intrinsics.txt",
                     "core/src/lib/cfgs.txt").strip()
    step("tables", changed.replace("\n", "\n" + " " * 11) or "as before")
    if new := new_intrinsics():
        print(f"           new intrinsics; those without a body in core/src/intrinsics need one in core/src/lib/intrins.rs: {' '.join(new)}")


ARCH_FOLDERS = ["library/stdarch/crates/core_arch/src/" + folder for folder in ("x86", "x86_64", "aarch64", "arm_shared", "wasm32")]


def llvm_names(version):
    """What core::arch declares of LLVM's for the processors that we have."""
    found = output("git", "-C", rusttests.checkout(version), "grep", "-hoE", r'"llvm\.[A-Za-z0-9_.]+"', version, "--", *ARCH_FOLDERS)
    names = {line.strip('"') for line in found.splitlines()}
    return {name for name in names if not name.startswith("llvm.arm.")}


def has_code(name, ours):
    """Is the name in `ours`, as it is or without the types at its end?"""
    name = name.removeprefix("llvm.")
    without_types = re.sub(r"(\.(v\d+)?[ifpu]\d+)+$", "", name)
    return bool({name, without_types, name.removeprefix("wasm.")} & ours)


def look_at_llvm_names(version, old):
    source = ROOT / "core/src"
    ours = {line.split(" ")[0] for table in ("sse.txt", "neon.txt") for line in (source / table).read_text().splitlines()}
    ours |= {name for file in ("sse.rs", "v128.rs") for name in re.findall(r'"([\w.]+)"', (source / file).read_text())}
    new = llvm_names(version) - llvm_names(old)
    missing = sorted(name for name in new if not has_code(name, ours))
    step("llvm", f"{len(new)} new names, {len(missing)} of them without code")
    if missing:
        print("           for tools/simdtab_x86.py, tools/simdtab.py or core/src/v128.rs, if the fns that call them worked before: " + " ".join(missing))


def pack_library(version, source):
    if any(path.startswith("std/") for path in packed_texts()) and packed_is(source):
        step("library", "is packed")
        return
    docs = rustversion.toolchain(version) / "share/doc/rust"
    if subprocess.run([sys.executable, ROOT / "tools/stdpack.py", COMPILER, source, docs]).returncode:
        stop(f"the compiler does not take the new library. Mend the compiler (or, for a while, std.patch), then call this again.\n"
             f"For one target: {COMPILER} --make-std TARGET --rust-src {source}")
    build()
    step("library", "packed")


def packed_is(source):
    """Is the text in std.z that of `source`?"""
    texts = packed_texts()
    library = source / "library"
    kept = stdpack.patched_lines()
    same = lambda path, text: (library / path).is_file() and stdpack.blank_comments((library / path).read_text(), kept.get(path, ())) == text
    return all(same(path, text) for path, text in texts.items())


# Uses what the compiler itself calls in the library: format_args!, derives, a table of fields.
SMALL_PROGRAM = """
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
struct Few { a: u8, b: Option<String> }
#[derive(Debug, Default)]
struct Many { a: u8, b: u8, c: u8, d: u8, e: u8, f: Few }
fn main() { println!("{:?} {:?}", "a b".split(' ').collect::<Vec<_>>(), Many::default()); }
"""
IT_SAYS = '["a", "b"] Many { a: 0, b: 0, c: 0, d: 0, e: 0, f: Few { a: 0, b: None } }'


def run_program(version):
    with tempfile.TemporaryDirectory() as folder:
        program = pathlib.Path(folder) / "a.rs"
        program.write_text(SMALL_PROGRAM)
        done = subprocess.run([COMPILER, program, "-o", program.with_suffix("")], stderr=subprocess.PIPE, text=True)
        if done.returncode:
            stop(f"a small program does not compile:\n{done.stderr[-2000:]}\nPerhaps the compiler calls an fn of the library that has changed (core_def in core/src/fmtc.rs, langitems.txt).")
        said = output(program.with_suffix("")).strip()
    if said != IT_SAYS:
        stop(f"a small program says {said!r}")
    step("program", output(COMPILER, "-V").strip())


# ---- tests/ui with the tests of both versions ----

def test_results(version, folder, here):
    """Runs tests/ui of `version` with the compiler of HEAD on the test machine, or with core/target/release/derust `here`."""
    file = folder / f"ui-{version}.json"
    environment = dict(os.environ, RUST_TESTS=version, RESULTS=str(file))
    print(f"\n==== tests of {version}", flush=True)
    command = ["tools/upstream_leaf.sh", "HEAD"]
    if here:
        # The history has only runs of the test machine.
        environment["UPSTREAM_LOG"] = str(folder / "runs-here.tsv")
        command = [sys.executable, "tools/upstream.py", "--cc", "core/target/release/derust", "--rust",
                   output(sys.executable, "tools/rusttests.py", version).strip(), "--json", str(file), "-j", "6"]
    subprocess.run(command, cwd=ROOT, env=environment, check=True)
    return file


def read_results(file):
    """{name#revision: (status, message)}"""
    return {r[0]: (r[1], r[2]) for r in json.loads(pathlib.Path(file).read_text())["results"]}


def compare(old, new, old_file, new_file):
    """Both results are of one compiler: what differs comes from the tests, not from us."""
    changes = TestChanges(old, new)
    before, after = read_results(old_file), read_results(new_file)
    path = lambda name: name.partition("#")[0] + ".rs"
    old_name = lambda name: changes.moved.get(path(name), path(name)).removesuffix(".rs") + "".join(name.partition("#")[1:])
    groups = collections.defaultdict(list)
    for name, (status, message) in sorted(after.items()):
        was = before.get(old_name(name), ("-",))[0]
        if path(name) in changes.added or was == "-":
            groups["added"].append((name, "", status, message))
        elif was != status:
            groups["changed" if path(name) in changes.changed else "the same"].append((name, was, status, message))
    now_named = {old_name(name) for name in after}
    gone = collections.Counter(status for name, (status, _) in before.items() if name not in now_named)
    print(f"\ntests/ui of {new} against {old}: {changes.summary()} files")
    for title in ("the same", "changed", "added"):
        show_group(title, groups[title])
    print(f"\ntests that are gone: {counts(gone)}")


def counts(counter):
    return ", ".join(f"{n} {status}" for status, n in counter.most_common()) or "none"


def show_group(title, results):
    print(f"\n{title} text: {counts(collections.Counter(f'{was} -> {now}'.removeprefix(' -> ') for _, was, now, _ in results))}")
    wanted = [r for r in results if r[1] or r[2] not in ("pass", "skip")]
    for name, was, now, message in wanted[:MOST_SHOWN]:
        print(f"  {name}: {was + ' -> ' if was else ''}{now}  {message[:120]}")


# ----

def previous_version(version):
    """What derust followed before: from HEAD, as the patch in the tree may have moved already."""
    known = rustversion.read(output("git", "-C", ROOT, "show", "HEAD:core/src/lib/std.patch"))[0]
    if known != version:
        return known
    for commit in output("git", "-C", ROOT, "log", "--format=%H", "--", "core/src/lib/std.patch").split():
        found = rustversion.read(output("git", "-C", ROOT, "show", f"{commit}:core/src/lib/std.patch"))[0]
        if found != version:
            return found
    sys.exit("there is no earlier version")


def look_at_own_tests(version, old):
    found, number = owntests.differences(version, old)
    step("own tests", f"{number} and those of several crates, {len(found)} of them differ")
    if found:
        stop(f"rustc {version} says something else of these: mend the tests, or the compiler if it is to follow:\n"
             + "\n".join(f"  {test} {what[:200]}" for test, what in found.items()))


def all_steps(version):
    old = previous_version(version)
    source = rust_source(version)
    clone(version)
    write_news(old, version, source)
    if rustversion.VERSION != version:
        build()
        move_patch(version, source)
    else:
        step("patch", f"is that of {version}")
    make_tables(version)
    build()
    pack_library(version, source)
    look_at_llvm_names(version, old)
    run_program(version)
    look_at_own_tests(version, old)
    stop(f"tools/quick.py and `tools/newrust.py {version} --ui` with a commit; docs/rust/{version}.md to be ticked off;\n"
         "  the messages of rustc that changed: tests of ours that quick.py shows; then the baseline (tools/upstream_leaf.sh HEAD --update)")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("version", nargs="?")
    parser.add_argument("--ui", action="store_true")
    parser.add_argument("--here", action="store_true")
    parser.add_argument("--compare", nargs=4, metavar=("OLD", "NEW", "FILE", "FILE"))
    args = parser.parse_args()
    if args.compare:
        return compare(*args.compare)
    if not args.version:
        parser.error("which version?")
    if not args.ui:
        return all_steps(args.version)
    old, folder = previous_version(args.version), work_folder(args.version)
    compare(old, args.version, test_results(old, folder, args.here), test_results(args.version, folder, args.here))


if __name__ == "__main__":
    main()
