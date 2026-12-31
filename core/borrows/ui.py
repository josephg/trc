#!/usr/bin/env python3
"""core/borrows/ui.py [COMPILER] [-v] [FILTER..]: what `derust-borrows` finds in rustc's tests/ui, against what rustc says there.

COMPILER (default: $DERUST) reads each body with core/body beside its own reader (`-Z core=check`) and prints a line for each fault. These are
compared by code and line with the errors of the .stderr. Of a test whose bodies core/body can't read, or calls wrong, nothing is asked.
    missed   rustc tells it and we don't
    too much we tell what rustc doesn't. In a test that rustc takes this must never be.
-v prints all of them, and what the bodies lack."""
import collections
import multiprocessing
import os
import re
import shutil
import subprocess
import sys
import tempfile
import types

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, f"{ROOT}/tools")
# The one that is tested here; tools/upstream.py leaves it out.
os.environ["DERUST_BORROWCK"] = "yes"
import upstream  # noqa: E402

# Of features that nobody can use yet: types that are lent on as `&mut` is, and bounds that say `String: Copy`.
KNOWN = {"reborrow/custom_mut", "trivial-bounds/trivial-bounds-inconsistent-copy"}
CODES = {"E0381", "E0382", "E0384", "E0507", "E0508", "E0509", "E0594", "E0596"}
CODES |= {"E0499", "E0500", "E0501", "E0502", "E0503", "E0505", "E0506", "E0524", "E0597", "E0713", "E0716", "E0515", "E0373"}
CODES |= {"E0309", "E0310", "E0521", "E0621", "E0626", "E0712"}
# Errors without a number.
WITHOUT = {"lifetime may not live long enough": "short", "captured variable cannot escape `FnMut` closure body": "fnmut"}


def code_of(number, words):
    return number or next((short for text, short in WITHOUT.items() if text in words), None)


def told_by_rustc(test):
    """{(code, line)} of the errors with one of these codes, and the codes of all others."""
    ours, others, words = set(), set(), set()
    name = re.escape(os.path.basename(test.path))
    for block in re.split(r"\n(?=(?:error|warning|note|help)\b)", upstream.stderr_text(test)):
        code = re.match(r"error(?:\[(E\d+)\])?: ([^\n]*)", block)
        if not code or re.match("error: aborting", block):
            continue
        place = re.search(r"--> [^\n]*" + name + r":(\d+):", block)
        number = code_of(code[1], code[2])
        if number in CODES or number in WITHOUT.values():
            ours.add((number, int(place[1]) if place else 0))
            words.add((number, int(place[1]) if place else 0, block.split("\n")[0].split(": ", 1)[1]))
        else:
            others.add(number or block.split("\n")[0][7:60])
    return ours, others, words


def one(path_and_name):
    path, name = path_and_name
    done = []
    try:
        revisions = upstream.load(path, name).revs or [None]
    except (OSError, ValueError):
        return done
    for revision in revisions:
        test = upstream.load(path, name, revision)
        test.need = set()
        arguments = upstream.flags(test)
        if test.skip:
            continue
        if test.d["aux-build"] or test.d["aux-crate"] or test.d["proc-macro"]:
            more, bad = upstream.auxiliary(test)
            if bad:
                continue
            arguments += more
        try:
            upstream.compile_(test, path, [*arguments, "--emit=metadata"])
        except FileNotFoundError:
            # A test that takes away the folder which it runs in.
            continue
        said = getattr(test, "said", "")
        name = re.escape(os.path.basename(test.path))
        told, unlike = set(), set()
        for block in re.split(r"\n(?=(?:error|warning|note|help)\b)", "\n" + said):
            code = re.match(r"error(?:\[(E\d+)\])?: ([^\n]*)", block)
            if not code or code[2].startswith("aborting"):
                continue
            place = re.search(r"--> [^\n]*" + name + r":(\d+):", block)
            number = code_of(code[1], code[2])
            if number in CODES or number in WITHOUT.values():
                told.add((number, int(place[1]) if place else 0, code[2]))
            else:
                unlike.add(f"{number or ''} {code[2][:80]}")
        found = {x[:2] for x in told}
        # Only of a test in which nothing else is wrong all bodies are looked at.
        lacks = sorted(unlike) + re.findall(r"[^\n]*panicked[^\n]*\n[^\n]*", said)
        wanted, others, words = told_by_rustc(test)
        both = {x[:2] for x in words} & found
        other_words = [(sorted(x[2] for x in words if x[:2] == at), sorted(x[2] for x in told if x[:2] == at)) for at in both]
        done.append((test.name, wanted, found, sorted(others), lacks, True, [x for x in other_words if x[0] != x[1]]))
    return done


def start(arguments):
    upstream.A = types.SimpleNamespace(**arguments)
    upstream.A.dir = tempfile.mkdtemp(dir=arguments["tmp"])


def main():
    os.environ.setdefault("CORES", "4")
    words = [x for x in sys.argv[1:] if x != "-v"]
    compiler = os.path.abspath(words.pop(0)) if words and os.path.exists(words[0]) else os.environ["DERUST"]
    rust = subprocess.run([sys.executable, f"{ROOT}/tools/rusttests.py"], stdout=subprocess.PIPE, text=True, check=True).stdout.strip()
    top = f"{rust}/tests/ui"
    tests = []
    for folder, _, files in os.walk(top):
        if "auxiliary" in folder.split("/"):
            continue
        for file in files:
            name = os.path.relpath(f"{folder}/{file}", top)[:-3]
            if file.endswith(".rs") and (not words or any(x in name for x in words)):
                tests.append((f"{folder}/{file}", name))
    tmp = tempfile.mkdtemp()
    arguments = dict(cc=compiler, cc_args=[], rust=rust, tmp=tmp, target="x86_64-unknown-linux-gnu", cross=False, lib=[], kind="ui", patience=1)
    try:
        upstream.images(types.SimpleNamespace(**arguments))
        with multiprocessing.Pool(int(os.environ.get("CORES", 4)), start, [arguments]) as pool:
            results = [x for done in pool.imap_unordered(one, sorted(tests), 8) for x in done]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    results.sort()
    wanted = found = missed = unread = more = unlike = 0
    lost, extra, accepted = collections.Counter(), collections.Counter(), 0
    for name, theirs, ours, others, lacks, was_read, other_words in results:
        wanted += len(theirs)
        found += len(theirs & ours)
        gone, new = theirs - ours, ours - theirs
        unlike += len(other_words)
        for rustc, we in other_words:
            print(f"words {name}\n    {rustc}\n    {we}")
        if gone and (lacks or not was_read):
            unread += len(gone)
            if "-v" in sys.argv:
                print(f"not read {name}: {sorted(gone)} {'; '.join(lacks)[:200]}{'' if was_read else 'no bodies'}")
        elif gone:
            missed += len(gone)
            lost.update(code for code, _ in gone)
            print(f"missed {name}: {sorted(gone)}; ours {sorted(ours)}")
        if new:
            more += len(new)
            extra.update(code for code, _ in new)
            accepted += not theirs and not others and name not in KNOWN
            print(f"too much {name}: {sorted(new)}; theirs {sorted(theirs)} {others if not theirs else ''}{'' if theirs or others else ' VALID'}")
    print(f"{len(results)} tests; of {wanted} errors {found} found, {unlike} of them in other words, {missed} missed {dict(lost)}, {unread} in tests whose bodies are not all read;")
    print(f"{more} too much {dict(extra)}, in {accepted} tests that rustc takes")
    # So many were found on 29 December 2026.
    return accepted > 0 or not words and found < 850


if __name__ == "__main__":
    sys.exit(main())
