#!/usr/bin/env python3
"""How much of what we tell with --error-format=json is as rustc tells it, field by field.

    tools/json_messages.py COMPILER [N]            N (400) of the tests of rustc in tests/ui, spread evenly
                                                   (RUSTC_TESTS: the directory above tests/ui, if it is elsewhere)
    tools/json_messages.py COMPILER FILE..         these files, and what differs in them

Both compilers read each file. A message of ours is compared with the one of rustc that has the same level, text and
place. A place is said to be the same if all that says where it is agrees; the other fields are compared for those.
Not compared: `rendered`, for which there is tools/messages.py, and the explanations of codes, which we do not tell.
"""
import collections
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))
import rustversion  # noqa: E402

USUAL = os.path.join(ROOT, "target", "rustc-tests", rustversion.VERSION)
TESTS = os.path.join(os.environ.get("RUSTC_TESTS", USUAL), "tests", "ui")
WHERE = ("file_name", "byte_start", "byte_end", "line_start", "line_end", "column_start", "column_end")
OTHERS = ("is_primary", "text", "label", "suggested_replacement", "suggestion_applicability", "expansion")
# What a test asks for that this tool does not do.
SKIPPED = re.compile(r"^\s*//@\s*(revisions|aux-|proc-macro|only-|needs-|stdin|incremental|build-pass|run-)", re.M)


def directive(text, name):
    return re.findall(rf"^\s*//@\s*{name}:\s*(.*)$", text, re.M)


def arguments(path):
    """The options for a test, or None if it is left out."""
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    if SKIPPED.search(text):
        return None
    edition = directive(text, "edition")
    flags = " ".join(directive(text, "compile-flags")).split()
    if any(flag.startswith(("--error-format", "--json", "-Zparse", "--target")) for flag in flags):
        return None
    return ["--edition", re.split(r"[.\s]", edition[0])[0] if edition else "2015", *flags]


def own_arguments(path):
    """The options for a file that is named: if it is none of rustc's tests it is of edition 2021."""
    options = arguments(path) if os.path.abspath(path).startswith(TESTS) else None
    return options or ["--edition", "2021"]


def messages(command, path, options):
    """What a compiler tells, or None if it ends badly."""
    with tempfile.TemporaryDirectory() as directory:
        output = ["-o", os.path.join(directory, "out")]
        env = dict(os.environ, RUSTC_BOOTSTRAP="1", RUSTUP_AUTO_INSTALL="0")
        whole = [*command, "--error-format=json", *options, path, *output]
        try:
            run = subprocess.run(whole, capture_output=True, text=True, errors="replace", timeout=60, env=env)
        except subprocess.TimeoutExpired:
            return None
    lines = [line for line in run.stderr.splitlines() if line.startswith("{")]
    try:
        told = [json.loads(line) for line in lines]
    except json.JSONDecodeError as error:
        print(f"no JSON for {path}: {error}")
        return None
    for message in told:
        in_one_library(message)
    return [x for x in told if x.get("$message_type") == "diagnostic" and x["level"] != "failure-note"]


def in_one_library(message):
    """rustc looks for the source of its library among what rustup has installed; ours is in the compiler."""
    for span in message.get("spans", []):
        if "/library/" in span["file_name"]:
            # Its files are not the same to the byte: ours has what stands for the parts that we do not need.
            span["file_name"] = re.sub(r"^\S*/library/", "/library/", span["file_name"])
            span["byte_start"] = span["byte_end"] = 0
        if span["expansion"]:
            in_one_library({"spans": [span["expansion"]["span"], span["expansion"]["def_site_span"]]})
    for child in message.get("children", []):
        in_one_library(child)


def place(span):
    return tuple(span[field] for field in WHERE)


def key(message):
    """What makes two messages the same one: with its first place, as the same is told of several."""
    primary = [span for span in message["spans"] if span["is_primary"]]
    start = (primary[0]["file_name"], primary[0]["byte_start"]) if primary else None
    return message["level"], message["message"], start


class Score:
    def __init__(self):
        self.same = collections.Counter()
        self.all = collections.Counter()
        self.different = []

    def count(self, field, same, what=None):
        self.all[field] += 1
        self.same[field] += same
        if not same and what:
            self.different.append(f"{field}: {what}")

    def compare_spans(self, of, ours, theirs):
        """`of`: whose places these are."""
        left = list(ours)
        for span in theirs:
            found = next((x for x in left if place(x) == place(span)), None)
            where = f"{span['file_name']}:{span['line_start']}:{span['column_start']}"
            self.count(f"{of}: places", found is not None, f"{where} {span['label'] or span['suggested_replacement']!r}")
            if found is None:
                continue
            left.remove(found)
            for field in OTHERS:
                if span[field] is not None or found[field] is not None:
                    self.count(f"{of}: {field}", span[field] == found[field], f"{where} {found[field]!r} for {span[field]!r}")
        for span in left:
            self.count(f"{of}: no places too many", False, f"{span['line_start']}:{span['column_start']} {span['label']!r}")

    def compare(self, ours, theirs):
        """Two texts of the same error."""
        code = lambda x: x["code"] and x["code"]["code"]
        self.count("code", code(ours) == code(theirs), f"{code(ours)} for {code(theirs)}")
        self.compare_spans("message", ours["spans"], theirs["spans"])
        left = list(ours["children"])
        for child in theirs["children"]:
            found = next((x for x in left if (x["level"], x["message"]) == (child["level"], child["message"])), None)
            self.count("children", found is not None, f"{child['level']}: {child['message']}")
            if found is not None:
                left.remove(found)
                self.compare_spans("child", found["spans"], child["spans"])
        for child in left:
            self.count("no children too many", False, f"{child['level']}: {child['message']}")
        same = [ours[field] == theirs[field] for field in ("message", "level", "spans", "children")]
        self.count("whole message", all(same))

    def report(self):
        for field in self.all:
            same, count = self.same[field], self.all[field]
            print(f"{field:40} {same:6} of {count:6}  {100 * same / count:5.1f} %")


def compare_file(compiler, path, options, score):
    """Adds what is told of a file to the score."""
    ours = messages([compiler], path, options)
    theirs = messages(["rustc", f"+{rustversion.VERSION}"], path, options)
    if ours is None or theirs is None:
        return
    left = list(ours)
    for message in theirs:
        found = next((x for x in left if key(x) == key(message)), None)
        score.count("messages", found is not None, f"{message['level']}: {message['message']}")
        if found is not None:
            left.remove(found)
            score.compare(found, message)


def sample(count):
    """Files that are spread evenly over the tests that are to fail."""
    found = []
    for directory, _, names in sorted(os.walk(TESTS)):
        found += [os.path.join(directory, name) for name in sorted(names) if name.endswith(".rs")]
    known = [(path, arguments(path)) for path in found if os.path.exists(path[:-3] + ".stderr")]
    known = [x for x in known if x[1] is not None]
    if not known:
        sys.exit(f"no tests in {TESTS}")
    return known[:: max(1, len(known) // count)]


def main():
    compiler, *rest = sys.argv[1:]
    compiler = os.path.abspath(compiler)
    files = [(path, own_arguments(path)) for path in rest if not path.isdigit()]
    tests = files or sample(int(rest[0]) if rest else 400)
    score = Score()

    def one(test):
        own = Score()
        compare_file(compiler, *test, own)
        return own

    with ThreadPoolExecutor(4) as pool:
        for (path, _), own in zip(tests, pool.map(one, tests)):
            score.same.update(own.same)
            score.all.update(own.all)
            if files and own.different:
                print(path, *own.different, sep="\n    ")
    score.report()


if __name__ == "__main__":
    main()
