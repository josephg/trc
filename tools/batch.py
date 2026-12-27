#!/usr/bin/env python3
"""Brings finished branches to main in batches.

A batch is a branch `merge-nextN` with a worktree of its own. The usual way:

    tools/batch.py status             what is open, what is in it, has it passed?
    tools/ready.py list               what agents have handed over
    tools/landing.py merge            merges that
    tools/landing.py go               checks, lands, opens the next batch and does all that follows

The single steps, for when something went wrong:

    tools/batch.py new                open the next batch, on top of the newest open one
    tools/batch.py next               the same if none is open
    tools/batch.py add COMMIT "TEXT"  merge a commit into the newest batch, if it was handed over (else --draft)
    tools/batch.py try                only rustc's tests/ui, about two minutes
    tools/batch.py check              the whole of tools/check.sh and tests/ui, about ten minutes
    tools/batch.py land               move main forward to the batch, if exactly this commit has passed

`--batch N` takes another batch than the newest. After a conflict: resolve it, `git add`, then
`tools/batch.py add --continue "TEXT"`.

Nothing here deletes files, pushes, or changes a branch other than the batch, `main` and `next`.
What happened is written to target/batch/log.txt, the state is in target/batch/state.json.
"""
import argparse
import glob
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time

import idiom
import triage

HOST = os.environ.get("DERUST_HOST", "leaf")
REMOTE_ROOT = "src/derust"
SOURCE_DIRS = ["core", "tests", "tools", "docs", "experiments", "bench"]
MAX_NEW_FILES = 400
COUNTS_LINE = re.compile(r"^COUNTS = .*$", re.M)
CONFLICT_MARK = re.compile(r"^(<<<<<<<|>>>>>>>) ", re.M)

# Runs on HOST. $1 is the directory of the batch below the root.
REMOTE_CHECK = """
root=$HOME/src/derust
cd "$root/$1" || exit 1
mkdir -p target "$root/target/tmp"
[ -e target/bench ] || ln -s "$root/target/bench" target/bench
touch core/src/main.rs
echo $$ > target/check.pid
export RUSTUP_AUTO_INSTALL=0
export CARGO_HOME=$root/target/cargo-home
export TMPDIR=$root/target/tmp
export JOBS=12 CORES=24 # check.py: four steps at once with half of JOBS each
# A batch that lands goes before what else runs there.
export TURN_WEIGHT=1000
"$root/busy" timeout 3600 tools/check.sh
result=$?
[ $result != 124 ] || echo "FAIL: the check ran out of time (one hour), what is missing above was not run"
exit $result
"""

# What tests/ui gave, in the folder of the batch, and the baseline in tests/upstream. Only with the real library.
UI = "ui-real.txt"
# How close the messages in them are to rustc's.
MESSAGES = "ui-messages.txt"

# Runs on HOST: makes the images of the real library once, before many tests want them. $1: commit.
REMOTE_IMAGES = """
cd "$HOME/src/derust/target/upstream" || exit 1
export DERUST_CACHE=$HOME/src/derust/target/std
echo 'fn main() {}' > tmp/empty.rs
for optimise in "" -O; do
    bin/derust-$1 --std real $optimise tmp/empty.rs -o tmp/empty
done
"""


class Failed(Exception):
    """Something the user of this tool has to look at."""


# ---- what differs from one computer to the next ----

def local(name):
    """A value of target/batch/local.json, which is not in the repository; None if it is not there."""
    path = os.path.join(STATE_DIR, "local.json")
    if not os.path.exists(path):
        return None
    with open(path) as f:
        return json.load(f).get(name)


def in_slot(command):
    """The command, waiting for its turn if this computer has a limit on what runs at once."""
    slot = local("slot")
    return [slot, *command] if slot else command


# ---- running commands ----

def how_it_ended(code):
    """An exit code of subprocess in words: a program that crashed often says nothing itself."""
    if code < 0:
        return f"killed by {signal.Signals(-code).name}"
    if code > 128 and code - 128 in set(signal.Signals):
        return f"exit {code}, perhaps killed by {signal.Signals(code - 128).name}"
    return f"exit {code}"


def run(*command, cwd=None, check=True):
    """The output of a command; an error with what it said if it fails."""
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    if check and done.returncode != 0:
        raise Failed(f"{' '.join(command)}: {how_it_ended(done.returncode)}\n{done.stdout}{done.stderr}")
    return done.stdout.strip()


def git(*arguments, cwd=None, check=True):
    return run("git", *arguments, cwd=cwd, check=check)


def on_host(script, *arguments, log=None):
    """Runs a script on HOST; its output goes to the file `log`, if there is one."""
    command = ["ssh", HOST, "bash", "-s", "--", *arguments]
    if log is None:
        return subprocess.run(command, input=script, capture_output=True, text=True).stdout.strip()
    with open(log, "w") as out:
        subprocess.run(command, input=script, stdout=out, stderr=subprocess.STDOUT, text=True)
    return ""


# ---- where things are ----

def main_checkout():
    common = git("rev-parse", "--path-format=absolute", "--git-common-dir")
    return os.path.dirname(common)


ROOT = main_checkout()
STATE_DIR = os.path.join(ROOT, "target", "batch")
STATE_FILE = os.path.join(STATE_DIR, "state.json")
LOG_FILE = os.path.join(STATE_DIR, "log.txt")


def load_state():
    """{batch number: the commit that passed the check}"""
    if not os.path.exists(STATE_FILE):
        return {}
    with open(STATE_FILE) as f:
        return json.load(f)


def save_passed(batch, commit):
    state = load_state()
    state[str(batch.number)] = commit
    with open(STATE_FILE, "w") as f:
        json.dump(state, f, indent=1)


def note(text):
    line = f"{time.strftime('%Y-%m-%d %H:%M')} {text}"
    print(line)
    with open(LOG_FILE, "a") as f:
        f.write(line + "\n")


class Batch:
    def __init__(self, number):
        self.number = number
        self.branch = f"merge-next{number}"

    @property
    def commit(self):
        return git("rev-parse", "--short=8", self.branch, cwd=ROOT)

    @property
    def tree(self):
        """The worktree that has the branch checked out."""
        path = None
        for line in git("worktree", "list", "--porcelain", cwd=ROOT).splitlines():
            if line.startswith("worktree "):
                path = line.removeprefix("worktree ")
            elif line == f"branch refs/heads/{self.branch}":
                return path
        raise Failed(f"{self.branch} is checked out nowhere")

    def file(self, name):
        return os.path.join(STATE_DIR, f"{self.number}.{name}")

    def passed(self):
        return load_state().get(str(self.number)) == self.commit

    def need_clean(self):
        changes = git("status", "--porcelain", "--untracked-files=no", cwd=self.tree)
        if changes:
            raise Failed(f"{self.tree} has changes:\n{changes}")


def batch_numbers():
    names = git("for-each-ref", "--format=%(refname:short)", "refs/heads/merge-next*", cwd=ROOT).split()
    return sorted(int(n.removeprefix("merge-next")) for n in names if re.fullmatch(r"merge-next\d+", n))


def is_ancestor(older, newer):
    command = ["git", "merge-base", "--is-ancestor", older, newer]
    return subprocess.run(command, cwd=ROOT).returncode == 0


def is_landed(number):
    """The newest one may be where main is because nothing is in it yet."""
    if not is_ancestor(f"merge-next{number}", "main"):
        return False
    with open(LOG_FILE) as f:
        return number < batch_numbers()[-1] or f"batch {number}: LANDED" in f.read()


def open_batches():
    return [Batch(n) for n in batch_numbers() if not is_landed(n)]


def chosen_batch(args):
    if args.batch:
        return Batch(args.batch)
    batches = open_batches()
    if not batches:
        raise Failed("no batch is open: tools/batch.py new")
    return batches[-1]


# ---- status and new ----

def status(args):
    for batch in open_batches():
        verdict = "has passed" if batch.passed() else "not checked"
        print(f"batch {batch.number}: {batch.commit}, {verdict}, {batch.tree}")
        for line in git("log", "--first-parent", "--format=%h %s", f"main..{batch.branch}", cwd=ROOT).splitlines():
            print("    " + line[:120])
    print("main:", git("log", "-1", "--format=%h %s", "main", cwd=ROOT)[:120])


def new(args):
    batches = open_batches()
    start = batches[-1].branch if batches else "main"
    batch = Batch(max(batch_numbers(), default=0) + 1)
    path = os.path.join(STATE_DIR, f"tree{batch.number}")
    git("worktree", "add", "-b", batch.branch, path, start, cwd=ROOT)
    note(f"batch {batch.number}: opened on {start}")
    return batch.number


# ---- add ----

def add(args):
    batch = chosen_batch(args)
    tree = batch.tree
    if args.go_on:
        text = args.commit
        commit = git("rev-parse", "--short=8", "MERGE_HEAD", cwd=tree)
    else:
        commit = git("rev-parse", "--short=8", args.commit + "^{commit}", cwd=tree)
        if not args.draft and not was_handed_over(commit):
            raise Failed(f"{commit} was not handed over (tools/ready.py), so it may be a draft; --draft takes it all the same")
        return merge_commit(batch, commit, args.text, args.new_files)
    finish_merge(batch, commit, text, args.new_files)


def was_handed_over(commit):
    refs = git("for-each-ref", "--format=%(refname)", "--points-at", commit, "refs/ready", cwd=ROOT)
    return bool(refs) or commit == git("rev-parse", "--short=8", "main", cwd=ROOT)


def merge_commit(batch, commit, text, most_new_files=MAX_NEW_FILES):
    batch.need_clean()
    refuse_unwanted_history(commit)
    subprocess.run(["git", "merge", "--no-ff", "--no-commit", commit], cwd=batch.tree, capture_output=True)
    finish_merge(batch, commit, text, most_new_files)


def finish_merge(batch, commit, text, most_new_files=MAX_NEW_FILES):
    tree = batch.tree
    if not text:
        raise Failed("a text for the merge commit is missing")
    refuse_strange_files(tree, most_new_files)
    refuse_old_forms(tree, commit)
    settle_test_counts(tree)
    show_conflicts(tree)
    set_test_counts(tree)
    git("add", "core", "tests", "tools", "docs", "experiments", cwd=tree)
    warn_without_tests(tree)
    git("commit", "-m", with_trailer(text), cwd=tree)
    note(f"batch {batch.number}: + {commit} {text} = {batch.commit}")


def refuse_old_forms(tree, commit):
    """No branch brings more of what the refactoring takes out: numbers with a hidden meaning, raw pointers and so on."""
    base = git("merge-base", "HEAD", commit, cwd=tree).strip()  # what the batch has already was asked when it came
    grown = idiom.new(base, commit)
    if not grown or git("rev-parse", commit) == git("rev-parse", "main"):
        return
    for kind, (n, lines) in grown.items():
        print(f"{n} more of {kind}: {idiom.KINDS[kind][1]}", *lines[:6], sep="\n    ")
    why = idiom.reason(base, commit) + [x for x in [os.environ.get("OLD_FORMS")] if x]
    if not why:
        raise Failed(f"{commit} has more of the old forms than main; see tools/idiom.py --new")
    print("allowed:", *why)


def lacks_test(changed):
    """Is the compiler among the changed files, but no test of our own?"""
    compiler = any(name.startswith("core/src/") for name in changed)
    tested = any(name.startswith("tests/") and not name.startswith("tests/upstream/") for name in changed)
    return compiler and not tested


def warn_without_tests(tree):
    """A bug that rustc's tests do not catch needs a test of our own. Only a warning: a faster compiler needs none."""
    if lacks_test(git("diff", "--cached", "--name-only", "HEAD", cwd=tree).splitlines()):
        print("batch.py: NO TEST: this changes the compiler but nothing in tests/. Does it mend a bug?")


def with_trailer(text):
    """$BATCH_TRAILER, or "trailer" in local.json: lines for the end of every commit message."""
    trailer = os.environ.get("BATCH_TRAILER") or local("trailer")
    return f"{text}\n\n{trailer}" if trailer else text


def refuse_unwanted_history(commit):
    """target/batch/never.txt lists commits that must never get into main."""
    path = os.path.join(STATE_DIR, "never.txt")
    if not os.path.exists(path):
        return
    with open(path) as f:
        unwanted = f.read().split()
    for bad in unwanted:
        if is_ancestor(bad, commit):
            raise Failed(f"{commit} has {bad} in its history, which must not get into main")


def refuse_strange_files(tree, most=MAX_NEW_FILES):
    """Build output that slipped in shows as files in unusual places or as very many; `most`: as many as somebody has looked at."""
    added = git("diff", "--cached", "--name-only", "--diff-filter=A", cwd=tree).splitlines()
    strange = [f for f in added if f.split("/")[0] not in SOURCE_DIRS]
    if strange or len(added) > most:
        raise Failed(f"{len(added)} new files, in unusual places: {strange[:5]}\n"
                     f"Nothing is committed. To give up: git -C {tree} merge --abort")


def settle_test_counts(tree):
    """The line with the numbers of tests in check.py is computed anew, so a conflict there means nothing."""
    path = os.path.join(tree, "tools/check.py")
    with open(path) as f:
        text = f.read()
    conflict = r"<<<<<<< [^\n]*\n(COUNTS = [^\n]*\n)=======\nCOUNTS = [^\n]*\n>>>>>>> [^\n]*\n"
    settled = re.sub(conflict, r"\1", text)
    if settled != text and not CONFLICT_MARK.search(settled):
        with open(path, "w") as f:
            f.write(settled)
        git("add", "tools/check.py", cwd=tree)


def show_conflicts(tree):
    files = git("diff", "--name-only", "--diff-filter=U", cwd=tree).splitlines()
    if files:
        raise Failed("conflicts in:\n  " + "\n  ".join(files)
                     + f"\nResolve them in {tree}, `git add` them, then: tools/batch.py add --continue \"TEXT\"")


def set_test_counts(tree):
    """check.py fails if a list of tests gets shorter than the number that is written there."""
    counts = run("python3", "tools/check.py", "--counts", cwd=tree)
    path = os.path.join(tree, "tools/check.py")
    with open(path) as f:
        text = f.read()
    with open(path, "w") as f:
        f.write(COUNTS_LINE.sub(f"COUNTS = {counts}", text))


# ---- try and check ----

def run_ui_tests(batch, *options):
    """rustc's tests/ui with the real library. Returns False if they gave no result."""
    tree = batch.tree
    commit = git("rev-parse", "--short", "HEAD", cwd=tree)
    on_host(REMOTE_IMAGES, commit)
    command = ["tools/upstream_leaf.sh", "HEAD", "--cc-args=--std real", *options]
    environment = dict(os.environ, DERUST_HOST=HOST)
    with open(batch.file(UI), "w") as out:
        subprocess.run(command, cwd=tree, env=environment, stdout=out, stderr=subprocess.STDOUT)
    return ui_result(batch) is not None


def ui_result(batch):
    with open(batch.file(UI), errors="replace") as f:
        found = re.search(r"relevant (\d+), pass (\d+) = ([\d.]+%)", f.read())
    return found and triage.share_for_us(int(found[2]), int(found[1]))


def worse_than_baseline(batch):
    """What tools/upstream.py says of tests that got worse; empty if there are none. Not after --update."""
    with open(batch.file(UI), errors="replace") as f:
        found = re.search(r"^worse than.*?(?=^better than|\Z)", f.read(), re.M | re.S)
    text = found[0].strip() if found else "nothing to compare"
    return "" if re.match(r"worse than the baseline: 0\b", text) else text


def read_baseline(text):
    """{test: status} of a file in tests/upstream."""
    result, status = {}, None
    for line in text.splitlines():
        if line.startswith("= "):
            status = line[2:]
        elif line and not line.startswith("#"):
            folder, _, names = line.partition(": ")
            result.update({f"{folder}/{name}": status for name in names.split()})
    return result


def lost_tests(batch):
    """Tests that passed by the baseline in the batch, and do not by the one that its check has written."""
    old = read_baseline(git("show", f"{batch.branch}:tests/upstream/{UI}", cwd=ROOT))
    with open(batch.file("baseline-" + UI)) as f:
        new = read_baseline(f.read())
    return [f"{test}: {new.get(test, 'gap or skip')}" for test in sorted(old) if old[test] == "pass" and new.get(test) != "pass"]


def messages_result(batch):
    """How close the errors are to rustc's, and which tests lost something of that."""
    with open(batch.file(UI), errors="replace") as f:
        text = f.read()
    score = re.search(r"messages of \d+ tests: .*", text)
    changes = re.search(r"^messages less like rustc's: .*\n?(?:  .*\n?)*", text, re.M)
    return "\n".join(found[0].strip() for found in (score, changes) if found)


def report_ui(batch):
    print("tests/ui:", ui_result(batch) or "NO RESULT")
    print(messages_result(batch))


def try_batch(args):
    batch = chosen_batch(args)
    batch.need_clean()
    run_ui_tests(batch)
    report_ui(batch)
    print("\n" + (worse_than_baseline(batch) or "worse than the baseline: 0"))


def check(args):
    batch = chosen_batch(args)
    batch.need_clean()
    if not args.landed and not is_ancestor("main", batch.branch):
        raise Failed("main has commits that are not in the batch, so it could not land: tools/batch.py add main TEXT")
    commit = batch.commit
    note(f"batch {batch.number}: check of {commit} begins")
    started = time.time()
    checks = start_check_script(batch)
    ui_ok = run_ui_tests(batch, "--update")
    checks.wait()
    keep_new_baselines(batch)
    report_ui(batch)
    lost = lost_tests(batch)
    with open(batch.file("lost.txt"), "w") as f:
        f.write("".join(x + "\n" for x in lost))
    print(f"tests that passed before and do not now, all in {batch.file('lost.txt')}: {len(lost)}", *lost[:20], sep="\n    ")
    if batch.commit != commit:
        raise Failed("the batch got other commits during the check, so it counts for nothing")
    minutes = (time.time() - started) / 60
    if ui_ok and last_line(batch.file("check.txt")) == "all checks passed":
        save_passed(batch, commit)
        note(f"batch {batch.number}: {commit} has passed everything, {minutes:.0f} minutes")
    else:
        note(f"batch {batch.number}: {commit} FAILED")
        if not ui_ok:
            print(f"tests/ui gave no result: see the end of {batch.file(UI)}")
        show_first_failure(batch.file("check.txt"))
        sys.exit(1)


def start_check_script(batch):
    """Copies the sources to HOST and starts tools/check.sh there, without waiting for it."""
    tree = batch.tree
    directory = check_directory(batch)
    run("bash", "-c", ". tools/host.sh; host=$1; put_locks", "batch", HOST, cwd=tree)
    on_host('mkdir -p "$HOME/src/derust/$1"', directory)
    sources = [".cargo", "core", "tools", "tests", "docs", "bench/runtime"]
    run("rsync", "-aR", "--delete", "--exclude", "target", *sources, f"{HOST}:{REMOTE_ROOT}/{directory}/", cwd=tree)
    out = open(batch.file("check.txt"), "w")
    process = subprocess.Popen(["ssh", HOST, "bash", "-s", "--", directory],
                               stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT, text=True)
    process.stdin.write(REMOTE_CHECK)
    process.stdin.close()
    return process


def stop_check(batch):
    """After `check` was stopped here: stops what it has started on HOST, and makes the tree clean. tests/ui ends by itself in a minute or two."""
    on_host('cd "$HOME/src/derust/$1" && python3 tools/together.py --stop "$(cat target/check.pid)" .', check_directory(batch))
    git("checkout", "--", "tests/upstream", cwd=batch.tree)


def check_directory(batch):
    return f"target/check/next{batch.number}"


def keep_new_baselines(batch):
    """`--update` wrote what each test does now into the tree. It is kept for `land`, and the tree gets clean again."""
    for name in (UI, MESSAGES):
        shutil.copy(os.path.join(batch.tree, "tests/upstream", name), batch.file("baseline-" + name))
    git("checkout", "--", "tests/upstream", cwd=batch.tree)


def last_line(path):
    with open(path, errors="replace") as f:
        lines = f.read().splitlines()
    return lines[-1] if lines else ""


def show_first_failure(path):
    signs = re.compile(r"FAIL|BAD|DIFFERENT|MISSING|ORACLE-|^error|panicked| [1-9]\d* bad|run by nobody|there were")
    with open(path, errors="replace") as f:
        lines = f.read().splitlines()
    for i, line in enumerate(lines):
        if signs.search(line):
            print(f"the first sign, line {i + 1} of {path}:")
            print("\n".join("    " + x[:200] for x in lines[max(0, i - 5):i + 12]))
            return
    print(f"no sign of what failed in {path}; its last lines:")
    print("\n".join("    " + x[:200] for x in lines[-10:]))


# ---- land ----

def accepted_as_worse(batch):
    """The tests of rustc that got worse in the branches of this batch, each with a reason: see `ready.py check --accept-worse`."""
    names = set()
    for path in glob.glob(os.path.join(STATE_DIR, "ready", "*.json")):
        with open(path) as f:
            entry = json.load(f)
        merged = subprocess.run(["git", "merge-base", "--is-ancestor", entry["commit"], batch.commit], cwd=ROOT).returncode == 0
        if merged and entry["worse"]:
            names.update(re.findall(r"^  (\S+): ", entry["worse"], re.M))
    return names


def land(args):
    batch = chosen_batch(args)
    if args.anyway:
        note(f"batch {batch.number}: lands without a passed check: {args.anyway}")
    elif not batch.passed():
        raise Failed(f"batch {batch.number}: {batch.commit} has not passed the check")
    known = accepted_as_worse(batch)
    lost = [x for x in lost_tests(batch) if x.split(": ")[0] not in known]
    if len(lost) > args.accept_worse and not args.anyway:
        raise Failed(f"{len(lost)} tests of rustc got worse, {args.accept_worse} were expected; if that is right: --accept-worse {len(lost)}\n  "
                     + "\n  ".join(lost[:20]))
    merge_into_main(batch)
    note(f"batch {batch.number}: LANDED as {batch.commit}; tests/ui {ui_result(batch)}")
    renew_baselines(batch)
    git("branch", "--force", "next", "main", cwd=ROOT)
    print("what follows a landing is done by tools/landing.py go")


def merge_into_main(batch):
    if git("branch", "--show-current", cwd=ROOT) != "main":
        raise Failed(f"{ROOT} does not have main checked out")
    if git("status", "--porcelain", "--untracked-files=no", cwd=ROOT):
        raise Failed(f"{ROOT} has changes")
    git("merge", "--ff-only", batch.branch, cwd=ROOT)
    git("branch", "--force", "next", "main", cwd=ROOT)


def next_batch(args):
    """After a landing: a batch that is open."""
    if not open_batches():
        new(args)


def renew_baselines(landed):
    """Commits to main what the tests of the landed batch gave, and the history of all runs. Branches are compared with that."""
    for name in (UI, MESSAGES):
        shutil.copy(landed.file("baseline-" + name), os.path.join(ROOT, "tests/upstream", name))
    run("python3", "tools/upstream_log.py", "--remote", HOST, cwd=ROOT)
    git("add", "tests/upstream", "docs/upstream-history.tsv", cwd=ROOT)
    git("commit", "-m", with_trailer(f"Baselines of tests/ui after batch {landed.number}"), cwd=ROOT)


# ---- command line ----

def arguments():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--batch", type=int, help="number of the batch; default: the newest open one")
    commands = parser.add_subparsers(required=True)
    simple = {"status": status, "new": new, "try": try_batch, "check": check, "land": land, "next": next_batch}
    for name, function in simple.items():
        command = commands.add_parser(name)
        command.set_defaults(function=function)
        if name == "check":
            command.add_argument("--landed", action="store_true", help="it is on main already, which may have gone on")
        if name == "land":
            command.add_argument("--accept-worse", type=int, default=0, metavar="N", help="so many tests of rustc may get worse")
            command.add_argument("--anyway", metavar="REASON", help="land although the check failed or did not see the newest commits; what is broken gets mended next")
    adding = commands.add_parser("add")
    adding.add_argument("--continue", dest="go_on", action="store_true", help="after conflicts were resolved")
    adding.add_argument("--draft", action="store_true", help="a commit that was not handed over")
    adding.add_argument("--new-files", type=int, default=MAX_NEW_FILES, metavar="N", help="so many new files are right: they were looked at")
    adding.add_argument("commit", help="the commit; with --continue the text")
    adding.add_argument("text", nargs="?", help="of the merge commit")
    adding.set_defaults(function=add)
    return parser.parse_args()


def main():
    args = arguments()
    os.makedirs(STATE_DIR, exist_ok=True)
    try:
        args.function(args)
    except Failed as problem:
        sys.exit(f"batch.py: {problem}")


if __name__ == "__main__":
    main()
