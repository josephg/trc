#!/usr/bin/env python3
"""Takes a batch from the merge to all that follows a landing, in one go. Start it once, in the background.

    tools/ready.py list                   what is waiting
    tools/landing.py merge [NAME..]       merges what is waiting (all, or these) into the newest batch
    tools/landing.py go                   checks the newest batch on Linux and on the Mac, lands it, and does what follows:
                                          fuzzer, next batch, main folder, FreeBSD, compile time, tidying up

`go` stops before the landing if anything fails or a test of rustc got worse (`--accept-worse N` after a look at it).
What follows a landing does not stop at a failure, it is in the report. Outputs: target/batch/N.*.txt.
target/batch/local.json has what does not belong into the repository: "trailer" of commit messages, "slot" (a command
that limits what runs on the Mac at once), "freebsd" (the machine for those tests).
"""
import argparse
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import batch
import ready
from batch import Failed, git, note

PENDING_ROWS = os.path.join(batch.STATE_DIR, "creep-rows.txt")


# ---- merge ----

def merge(args):
    waiting = ready.entries()
    unknown = set(args.names) - {e["name"] for e in waiting}
    if unknown:
        raise Failed("not on the list: " + ", ".join(sorted(unknown)))
    for entry in waiting:
        if not args.names or entry["name"] in args.names:
            batch.merge_commit(batch.chosen_batch(args), entry["commit"], entry["text"])


# ---- check and land ----

def logged(target, name, command, cwd, **environment):
    """Runs a command with its output in N.NAME.txt. Returns (passed, the last lines)."""
    path = target.file(name + ".txt")
    with open(path, "w") as out:
        done = subprocess.run(command, cwd=cwd, env=dict(os.environ, **environment), stdout=out, stderr=subprocess.STDOUT)
    lines = [x for x in ready.read(path).splitlines() if x.strip()]
    if done.returncode != 0:
        lines.append(batch.how_it_ended(done.returncode))
    return done.returncode == 0, lines


def check_everywhere(target, args):
    """tools/check.sh and tests/ui on Linux, tools/maccheck.py here, at the same time."""
    with ThreadPoolExecutor() as pool:
        mac = pool.submit(logged, target, "mac", ["python3", "tools/maccheck.py"], target.tree)
        linux_passed = True
        try:
            batch.check(args)
        except (Failed, SystemExit) as problem:
            print(problem if isinstance(problem, Failed) else "Linux: FAILED, see above")
            linux_passed = False
        mac_passed, lines = mac.result()
    print("on the Mac:\n" + "\n".join("    " + x[:200] for x in lines))
    return linux_passed and mac_passed


def go(args):
    target = batch.chosen_batch(args)
    commit_pending_rows(target)
    if not target.passed() or not args.skip_check:
        if not check_everywhere(target, args):
            raise Failed(f"batch {target.number} does not land")
    before = git("rev-parse", "main", cwd=batch.ROOT)
    batch.land(args)
    after_landing(target, before)


# ---- what follows a landing ----

def after_landing(landed, before):
    tools = os.path.join(landed.tree, "tools")
    report = [("fuzzer", *logged(landed, "fuzzloop", ["tools/fuzzloop.sh", "main"], landed.tree)),
              ("next batch", *logged(landed, "new", ["python3", f"{tools}/batch.py", "next"], landed.tree))]
    jobs = {"main folder, FreeBSD": main_folder_and_freebsd, "compile time": compile_time, "tidying up": tidy}
    with ThreadPoolExecutor() as pool:
        running = {name: pool.submit(job, landed, before) for name, job in jobs.items()}
        report += [(name, *job.result()) for name, job in running.items()]
    print("\nafter the landing:")
    for name, passed, lines in report:
        print(f"  {'ok' if passed else 'FAILED'}: {name}")
        print("\n".join("      " + x[:220] for x in lines[-40 if name == "compile time" else -3:]))


def main_folder_and_freebsd(landed, _):
    build = ["cargo", "build", "--release", "--offline", "--manifest-path", "core/Cargo.toml"]
    passed, lines = logged(landed, "main", batch.in_slot(build), batch.ROOT)
    machine = batch.local("freebsd")
    if not passed or not machine:
        return passed, lines
    # That of the landed tree has the same source, and nobody builds there any more.
    compiler = os.path.join(landed.tree, "core/target/release/derust")
    passed, lines = logged(landed, "freebsd", ["tools/freebsd.sh", compiler], landed.tree, REMOTE=machine)
    return passed, [x for x in lines if not x.endswith(" ok")]


def compile_time(landed, before):
    command = ["tools/creep.sh", "--note", f"batch {landed.number}", landed.commit, before]
    passed, lines = logged(landed, "creep", command, landed.tree)
    # The new line of the account goes into the next batch: this one is history.
    added = [x[1:] for x in git("diff", "-U0", "docs/CREEP.md", cwd=landed.tree).splitlines() if x.startswith("+|")]
    with open(PENDING_ROWS, "a") as f:
        f.writelines(x + "\n" for x in added)
    git("checkout", "--", "docs/CREEP.md", cwd=landed.tree)
    if not passed:
        return passed, lines
    grew = [f"!!! {x}: find out why before the next landing" for x in lines if x.startswith("GREW")]
    return not grew, [x[:70] for x in lines if re.match(r"\w+ +-j\d|  M instr|  +before the features|  real ", x)] + grew


def commit_pending_rows(target):
    if not os.path.exists(PENDING_ROWS) or not ready.read(PENDING_ROWS):
        return
    target.need_clean()
    with open(os.path.join(target.tree, "docs/CREEP.md"), "a") as f:
        f.write(ready.read(PENDING_ROWS))
    git("commit", "-m", batch.with_trailer("CREEP.md: what the last landing cost"), "docs/CREEP.md", cwd=target.tree)
    os.remove(PENDING_ROWS)


def tidy(landed, _):
    jobs = [(f"tidy-{host}", "tidy.py", {"DERUST_HOST": host}) for host in ("leaf", "simbox")] + [("macspace", "macspace.py", {})]
    done = [(name, *logged(landed, name, ["python3", f"tools/{tool}", "--go"], landed.tree, **more)) for name, tool, more in jobs]
    return all(passed for _, passed, _ in done), [f"{name}: {line}" for name, _, lines in done for line in lines[-1:]]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--batch", type=int, help="number of the batch; default: the newest open one")
    commands = parser.add_subparsers(required=True)
    merging = commands.add_parser("merge")
    merging.add_argument("names", nargs="*")
    merging.set_defaults(function=merge)
    going = commands.add_parser("go")
    going.add_argument("--accept-worse", type=int, default=0, metavar="N", help="so many tests of rustc may get worse")
    going.add_argument("--skip-check", action="store_true", help="if exactly this commit has passed already")
    going.set_defaults(function=go)
    args = parser.parse_args()
    try:
        args.function(args)
    except Failed as problem:
        sys.exit(f"landing.py: {problem}")


if __name__ == "__main__":
    main()
