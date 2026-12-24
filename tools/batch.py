#!/usr/bin/env python3
"""Brings finished branches to main in batches.

A batch is a branch `merge-nextN` with a worktree of its own. The usual way:

    tools/batch.py status             what is open, what is in it, has it passed?
    tools/batch.py new                open the next batch, on top of the newest open one
    tools/batch.py add COMMIT "TEXT"  merge a branch into the newest batch
    tools/batch.py try                only rustc's tests/ui, about two minutes
    tools/batch.py check              the whole of tools/check.sh and tests/ui, about ten minutes
    tools/batch.py land               move main forward to the batch, if exactly this commit has passed

`--batch N` takes another batch than the newest. After a conflict: resolve it, `git add`, then
`tools/batch.py add --continue "TEXT"`.

Nothing here deletes files, pushes, or changes a branch other than the batch, `main` and `next`.
What happened is written to target/batch/log.txt, the state is in target/batch/state.json.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time

HOST = os.environ.get("DERUST_HOST", "leaf")
REMOTE_ROOT = "src/derust"
SOURCE_DIRS = ["core", "tests", "tools", "docs", "bench"]
MAX_NEW_FILES = 300
COUNTS_LINE = re.compile(r"^need rejects .*$", re.M)
CONFLICT_MARK = re.compile(r"^(<<<<<<<|>>>>>>>) ", re.M)

# Runs on HOST. $1 is the directory of the batch below the root.
REMOTE_CHECK = """
root=$HOME/src/derust
cd "$root/$1" || exit 1
mkdir -p target "$root/target/tmp"
[ -e target/bench ] || ln -s "$root/target/bench" target/bench
touch core/src/main.rs
export RUSTUP_AUTO_INSTALL=0
export CARGO_HOME=$root/target/cargo-home
export TMPDIR=$root/target/tmp
export JOBS=12
"$root/busy" timeout 1500 tools/check.sh
"""

# Runs on HOST: makes the images of the real library once, before many tests want them. $1: commit, $2: rust-src.
REMOTE_IMAGES = """
cd "$HOME/src/derust/target/upstream" || exit 1
echo 'fn main() {}' > tmp/empty.rs
for optimise in "" -O; do
    bin/derust-$1 --std real --rust-src "$2" $optimise tmp/empty.rs -o tmp/empty
done
"""


class Failed(Exception):
    """Something the user of this tool has to look at."""


# ---- running commands ----

def run(*command, cwd=None, check=True):
    """The output of a command; an error with what it said if it fails."""
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    if check and done.returncode != 0:
        raise Failed(f"{' '.join(command)}\n{done.stdout}{done.stderr}")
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
    return is_ancestor(f"merge-next{number}", "main")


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


# ---- add ----

def add(args):
    batch = chosen_batch(args)
    tree = batch.tree
    if args.go_on:
        text = args.commit
        commit = git("rev-parse", "--short=8", "MERGE_HEAD", cwd=tree)
    else:
        text = args.text
        batch.need_clean()
        commit = git("rev-parse", "--short=8", args.commit + "^{commit}", cwd=tree)
        refuse_unwanted_history(commit)
        subprocess.run(["git", "merge", "--no-ff", "--no-commit", commit], cwd=tree, capture_output=True)
    if not text:
        raise Failed("a text for the merge commit is missing")
    refuse_strange_files(tree)
    settle_test_counts(tree)
    show_conflicts(tree)
    set_test_counts(tree)
    git("add", "core", "tests", "tools", "docs", cwd=tree)
    git("commit", "-m", with_trailer(text), cwd=tree)
    note(f"batch {batch.number}: + {commit} {text} = {batch.commit}")


def with_trailer(text):
    """$BATCH_TRAILER: lines for the end of every commit message."""
    trailer = os.environ.get("BATCH_TRAILER", "")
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


def refuse_strange_files(tree):
    added = git("diff", "--cached", "--name-only", "--diff-filter=A", cwd=tree).splitlines()
    strange = [f for f in added if f.split("/")[0] not in SOURCE_DIRS]
    if strange or len(added) > MAX_NEW_FILES:
        raise Failed(f"{len(added)} new files, in unusual places: {strange[:5]}\n"
                     f"Nothing is committed. To give up: git -C {tree} merge --abort")


def settle_test_counts(tree):
    """The line with the numbers of tests in check.sh is computed anew, so a conflict there means nothing."""
    path = os.path.join(tree, "tools/check.sh")
    with open(path) as f:
        text = f.read()
    conflict = r"<<<<<<< [^\n]*\n(need rejects [^\n]*\n)=======\nneed rejects [^\n]*\n>>>>>>> [^\n]*\n"
    settled = re.sub(conflict, r"\1", text)
    if settled != text and not CONFLICT_MARK.search(settled):
        with open(path, "w") as f:
            f.write(settled)
        git("add", "tools/check.sh", cwd=tree)


def show_conflicts(tree):
    files = git("diff", "--name-only", "--diff-filter=U", cwd=tree).splitlines()
    if files:
        raise Failed("conflicts in:\n  " + "\n  ".join(files)
                     + f"\nResolve them in {tree}, `git add` them, then: tools/batch.py add --continue \"TEXT\"")


def set_test_counts(tree):
    """check.sh fails if a list of tests gets shorter than the number that is written there."""
    path = os.path.join(tree, "tools/check.sh")
    with open(path) as f:
        text = f.read()
    start = text.index("all=(")
    end = text.index("\n", text.index("\nbig=("))
    lists = text[start:end]
    script = f"host=aarch64-apple-darwin\n{lists}\necho ${{#bad[@]}} ${{#here[@]}} ${{#wasm[@]}} ${{#cuts[@]}}"
    counts = run("bash", "-c", script, cwd=tree).split()
    line = COUNTS_LINE.search(text)[0]
    for name, count in zip(["rejects", "tests", "wasm", "cuts"], counts):
        line = re.sub(rf"need {name} \d+", f"need {name} {count}", line)
    with open(path, "w") as f:
        f.write(COUNTS_LINE.sub(lambda _: line, text))


# ---- try and check ----

def run_ui_tests(batch, *options):
    """rustc's tests/ui, with our own library and then with the real one. Returns False if one gave no result."""
    tree = batch.tree
    commit = git("rev-parse", "--short", "HEAD", cwd=tree)
    rust_src = f"{on_host('echo $HOME')}/{REMOTE_ROOT}/target/rust-src"
    run_ui_once(tree, batch.file("ui.txt"), "--shim", *options)
    on_host(REMOTE_IMAGES, commit, rust_src)
    run_ui_once(tree, batch.file("ui-real.txt"), f"--cc-args=--std real --rust-src {rust_src}", *options)
    return all(ui_result(batch, name) for name in ("ui.txt", "ui-real.txt"))


def run_ui_once(tree, log, *options):
    environment = dict(os.environ, DERUST_HOST=HOST)
    with open(log, "w") as out:
        command = ["tools/upstream_leaf.sh", "HEAD", *options]
        subprocess.run(command, cwd=tree, env=environment, stdout=out, stderr=subprocess.STDOUT)


def ui_result(batch, name):
    with open(batch.file(name), errors="replace") as f:
        found = re.search(r"relevant (\d+), pass (\d+) = ([\d.]+%)", f.read())
    return found and f"{found[2]} of {found[1]} ({found[3]})"


def report_ui(batch):
    print("own library:", ui_result(batch, "ui.txt") or "NO RESULT")
    print("real library:", ui_result(batch, "ui-real.txt") or "NO RESULT")


def try_batch(args):
    batch = chosen_batch(args)
    batch.need_clean()
    run_ui_tests(batch)
    report_ui(batch)
    for name in ("ui.txt", "ui-real.txt"):
        with open(batch.file(name), errors="replace") as f:
            text = f.read()
        found = re.search(r"^worse than.*?(?=^better than|\Z)", text, re.M | re.S)
        print(f"\n{name}: {found[0].strip() if found else 'nothing to compare'}")


def check(args):
    batch = chosen_batch(args)
    batch.need_clean()
    if not is_ancestor("main", batch.branch):
        raise Failed("main has commits that are not in the batch, so it could not land: tools/batch.py add main TEXT")
    commit = batch.commit
    note(f"batch {batch.number}: check of {commit} begins")
    started = time.time()
    checks = start_check_script(batch)
    ui_ok = run_ui_tests(batch, "--update")
    checks.wait()
    keep_new_baselines(batch)
    report_ui(batch)
    if batch.commit != commit:
        raise Failed("the batch got other commits during the check, so it counts for nothing")
    minutes = (time.time() - started) / 60
    if ui_ok and last_line(batch.file("check.txt")) == "all checks passed":
        save_passed(batch, commit)
        note(f"batch {batch.number}: {commit} has passed everything, {minutes:.0f} minutes")
    else:
        note(f"batch {batch.number}: {commit} FAILED")
        if not ui_ok:
            print(f"tests/ui gave no result: see the end of {batch.file('ui.txt')} and {batch.file('ui-real.txt')}")
        show_first_failure(batch.file("check.txt"))
        sys.exit(1)


def start_check_script(batch):
    """Copies the sources to HOST and starts tools/check.sh there, without waiting for it."""
    tree = batch.tree
    directory = f"target/check/next{batch.number}"
    run("bash", "-c", ". tools/host.sh; host=$1; put_locks", "batch", HOST, cwd=tree)
    on_host('mkdir -p "$HOME/src/derust/$1"', directory)
    sources = ["core", "tools", "tests", "docs"]
    run("rsync", "-a", "--delete", "--exclude", "target", *sources, f"{HOST}:{REMOTE_ROOT}/{directory}/", cwd=tree)
    out = open(batch.file("check.txt"), "w")
    process = subprocess.Popen(["ssh", HOST, "bash", "-s", "--", directory],
                               stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT, text=True)
    process.stdin.write(REMOTE_CHECK)
    process.stdin.close()
    return process


def keep_new_baselines(batch):
    """`--update` wrote what each test does now into the tree. It is kept for `land`, and the tree gets clean again."""
    for name in ("ui.txt", "ui-real.txt"):
        with open(os.path.join(batch.tree, "tests/upstream", name)) as f:
            text = f.read()
        with open(batch.file("baseline-" + name), "w") as f:
            f.write(text)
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

def land(args):
    batch = chosen_batch(args)
    if not batch.passed():
        raise Failed(f"batch {batch.number}: {batch.commit} has not passed the check")
    if git("branch", "--show-current", cwd=ROOT) != "main":
        raise Failed(f"{ROOT} does not have main checked out")
    if git("status", "--porcelain", "--untracked-files=no", cwd=ROOT):
        raise Failed(f"{ROOT} has changes")
    git("merge", "--ff-only", batch.branch, cwd=ROOT)
    git("branch", "--force", "next", "main", cwd=ROOT)
    note(f"batch {batch.number}: LANDED as {batch.commit}; real library {ui_result(batch, 'ui-real.txt')}")
    print("still to do, each by itself:\n"
          "  tools/fuzzloop.sh main          the endless fuzzer takes the new version\n"
          "  tools/batch.py baselines        into the next batch\n"
          "  cargo build --release           in core/ of the main checkout\n"
          "  tools/freebsd.sh, tools/creep.sh")


def baselines(args):
    """Commits what the tests of the last landed batch gave, and the history of all runs, to the newest open batch."""
    batch = chosen_batch(args)
    batch.need_clean()
    # A batch without a commit of its own is where main is, and looks landed.
    landed = [Batch(n) for n in batch_numbers() if n != batch.number and is_landed(n)][-1]
    for name in ("ui.txt", "ui-real.txt"):
        with open(landed.file("baseline-" + name)) as f:
            text = f.read()
        with open(os.path.join(batch.tree, "tests/upstream", name), "w") as f:
            f.write(text)
    run("python3", "tools/upstream_log.py", "--remote", HOST, cwd=batch.tree)
    git("add", "tests/upstream", "docs/upstream-history.tsv", cwd=batch.tree)
    git("commit", "-m", with_trailer(f"Baselines of tests/ui after batch {landed.number}"), cwd=batch.tree)
    note(f"batch {batch.number}: baselines of batch {landed.number}")


# ---- command line ----

def arguments():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--batch", type=int, help="number of the batch; default: the newest open one")
    commands = parser.add_subparsers(required=True)
    simple = {"status": status, "new": new, "try": try_batch, "check": check, "land": land, "baselines": baselines}
    for name, function in simple.items():
        commands.add_parser(name).set_defaults(function=function)
    adding = commands.add_parser("add")
    adding.add_argument("--continue", dest="go_on", action="store_true", help="after conflicts were resolved")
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
