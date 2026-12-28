#!/usr/bin/env python3
"""Takes a batch from the merge to all that follows a landing, in one go. Start it once, in the background.

    tools/ready.py list                   what is waiting
    tools/landing.py merge [NAME..]       merges what is waiting (all, or these) into the newest batch
    tools/landing.py quick                the usual way: two minutes of tests, then the newest batch is on main, and the next one is open
    tools/landing.py --mac full           everything over what is on main: all tests, tests/ui, this Mac, compile time, fuzzers, FreeBSD.
                                          Says what got worse since the last time; that is mended first
    tools/landing.py go                   checks the newest batch on Linux, lands it, and does what follows:
                                          next batch, compile time, fuzzers, tidying up
    tools/landing.py --mac go             the same with the checks on this Mac, its main folder and FreeBSD
    tools/landing.py --batch N after BEFORE   only what follows, if `go` died between; BEFORE: what main was before it

`go` stops before the landing if anything fails or a test of rustc got worse (`--accept-worse N` after a look at it).
What follows a landing does not stop at a failure, it is in the report. Outputs: target/batch/N.*.txt.
target/batch/local.json has what does not belong into the repository: "trailer" of commit messages, "slot" (a command
that limits what runs on the Mac at once), "freebsd" (the machine for those tests).
"""
import argparse
import os
import shlex
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import batch
import creep
import ready
import together
from batch import Failed, git, note

PENDING_ROWS = os.path.join(batch.STATE_DIR, "compile-speed-rows.txt")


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


def check_everywhere(target, on_mac):
    """tools/check.sh and tests/ui on Linux and, if asked for, tools/maccheck.py here at the same time. Before a landing the first that
    fails ends the other; over what is on main already both go on to their end, as each may find something."""
    linux = together.Command("Linux", ["python3", "-u", "tools/batch.py", "--batch", str(target.number), "check", *(["--landed"] if batch.is_landed(target.number) else [])], target.file("linux.txt"), target.tree)
    if not on_mac:
        return together.run([linux], on_end=show_end) is None
    mac = together.Command("Mac", ["python3", "-u", "tools/maccheck.py"], target.file("mac.txt"), target.tree)
    if batch.is_landed(target.number):
        with ThreadPoolExecutor(2) as both:
            return not any(list(both.map(lambda command: together.run([command], on_end=show_end), [linux, mac])))
    failed = together.run([linux, mac], on_end=show_end)
    if failed is mac and linux.process.returncode < 0:
        batch.stop_check(target)
    if failed:
        print(f"the check on {failed.name} has failed, so the other one was stopped if it was still at work")
    return failed is None


def show_end(command, passed):
    print(f"{command.name}: {'passed' if passed else 'FAILED'}, {command.seconds:.0f} s")
    lines = [x for x in command.output().splitlines() if x.strip()]
    print("\n".join("    " + x[:200] for x in lines[-60:]), flush=True)


def go(args):
    target = batch.chosen_batch(args)
    commit_pending_rows(target)
    if not args.anyway and not (target.passed() and args.skip_check):
        if not check_everywhere(target, args.mac):
            raise Failed(f"batch {target.number} does not land")
    before = git("rev-parse", "main", cwd=batch.ROOT)
    batch.land(args)
    after_landing(target, before, args.mac)


def after(args):
    if not args.batch:
        raise Failed("which batch? --batch N")
    after_landing(batch.Batch(args.batch), git("rev-parse", args.before, cwd=batch.ROOT), args.mac)


# ---- what follows a landing ----

def after_landing(landed, before, on_mac):
    tools = os.path.join(landed.tree, "tools")
    follow(landed, before, on_mac, [("next batch", *logged(landed, "new", ["python3", f"{tools}/batch.py", "next"], landed.tree)),
              ("tests that do not pass", *logged(landed, "triage", ["python3", f"{tools}/triage.py", "--line"], landed.tree))])


def follow(landed, before, on_mac, report=()):
    report = list(report)
    # No times: they need the machine for themselves, and the big single files that they measure are no yardstick any more (user, 28
    # December 2026). Each landing's release build is counted by itself; `compile_time` comes back with the crate of many files.
    jobs = {"fuzzers": fuzz, "tidying up": tidy}
    if on_mac:
        jobs["main folder, FreeBSD"] = main_folder_and_freebsd
    with ThreadPoolExecutor() as pool:
        running = {name: pool.submit(job, landed, before) for name, job in jobs.items()}
        report += [(name, *job.result()) for name, job in running.items()]
    print("\nafter the landing:")
    for name, passed, lines in report:
        print(f"  {'ok' if passed else 'FAILED'}: {name}")
        print("\n".join("      " + x[:220] for x in lines[-40 if name == "compile time" else -3:]))


# ---- small merges, and everything a few times a day ----

# What finds most in two minutes: programs that must run for each target and with -O, wrong ones that must be rejected, a program in
# two crates, real crates, and what is not slower than its length. A part of a name is enough.
# Without the borrow checker while that is written anew (27 December 2026): its agent tests it, on real programs, too, and
# tests/needs_borrowck.txt names what only it rejects. It is off by default (core/src/opts.rs). When it is done: loans and invariants come back here, and DERUST_BORROWCK goes from `quick`.
# Not compile-cost: the user, 28 December 2026: "ignore a few percent slowdown until the code is working and clean".
BEST = "unit,linux,wasm-O,realtests,split,rejected,rejects-asserting,bigtree,realcrates,growth,lists,format,latefuzz-g,tempfuzz,regfuzz,second-go,trees,warnings,procmac,all-errors,messages,crates,arms,projects,both-ways"
LAST_FULL = os.path.join(batch.STATE_DIR, "last-full.txt")


def quick(args):
    target = batch.chosen_batch(args)
    target.need_clean()
    if not batch.is_ancestor("main", target.branch):
        batch.merge_commit(target, "main", "Merge main")
    commit = target.commit
    passed, lines = logged(target, "quick", ["python3", "-u", "tools/quick.py", commit, "--only", BEST], target.tree, LANDING="1", DERUST_BORROWCK="no")
    print("\n".join(x[:300] for x in lines[-60:]), flush=True)
    if not passed:
        raise Failed(f"batch {target.number} does not land")
    batch.merge_into_main(target)
    note(f"batch {target.number}: LANDED as {commit}, with the short tests")
    batch.next_batch(args)


def full(args):
    """The tree of the batch that landed last has what is on main, and nobody changes it any more."""
    newest = batch.Batch(max(n for n in batch.batch_numbers() if batch.is_landed(n)))
    before = ready.read(LAST_FULL).strip() or "main~1"
    print(f"everything over {newest.commit}, batch {newest.number}; the last time it was {before}")
    if newest.commit == before:
        return print("nothing is new")
    args.landed = True
    passed = check_everywhere(newest, args.mac)
    lost = batch.lost_tests(newest) if os.path.exists(newest.file("baseline-" + batch.UI)) else ["tests/ui gave no result"]
    if not lost:
        batch.renew_baselines(newest)
    follow(newest, before, args.mac)
    with open(LAST_FULL, "w") as f:
        f.write(newest.commit)
    if not passed or lost:
        raise Failed(f"something got worse between {before} and {newest.commit}: {len(lost)} tests of tests/ui, and what is said above")


def main_folder_and_freebsd(landed, _):
    build = ["cargo", "build", "--release", "--locked", "--manifest-path", "core/Cargo.toml"]
    passed, lines = logged(landed, "main", batch.in_slot(build), batch.ROOT)
    machine = batch.local("freebsd")
    if not passed or not machine:
        return passed, lines
    # That of the landed tree has the same source, and nobody builds there any more.
    compiler = os.path.join(landed.tree, "core/target/release/derust")
    passed, lines = logged(landed, "freebsd", ["tools/freebsd.sh", compiler], landed.tree, REMOTE=machine)
    return passed, [x for x in lines if not x.endswith(" ok")]


def compile_time(landed, before):
    command = ["python3", "tools/creep.py", "--note", f"batch {landed.number}", landed.commit, before]
    passed, lines = logged(landed, "creep", command, landed.tree)
    # The new line of the account goes into the next batch: this one is history.
    added = [x[1:] for x in git("diff", "-U0", creep.ACCOUNT, cwd=landed.tree).splitlines() if x.startswith("+") and not x.startswith("+++")]
    with open(PENDING_ROWS, "a") as f:
        f.writelines(x + "\n" for x in added)
    git("checkout", "--", creep.ACCOUNT, cwd=landed.tree)
    if not passed:
        return passed, lines
    crates_passed, crates = crates_of_others(landed)
    lines += crates
    grew = [f"!!! {x}: find out why before the next landing" for x in lines if x.startswith("GREW")]
    return crates_passed and not grew, [x for x in lines if not x.startswith("GREW")] + grew


def crates_of_others(landed):
    """Repeats the kept calls for 272 crates with the compiler that tools/creep.py has built: about a minute. Only leaf has them."""
    command = f"""
        compiler=$(ls ~/src/derust/target/builds/{landed.commit[:8]}*-pgo-*/derust-pgo | tail -1)
        cd "${{compiler%-pgo-*}}" || exit 1
        export APPS=$HOME/src/derust/target/apps DERUST_CACHE=$HOME/src/derust/target/std
        ~/src/derust/busy timeout 900 bash -c 'python3 tools/slowcrates.py watch '$compiler'; a=$?; python3 tools/slowcrates.py watch '$compiler' -O && exit $a'
    """
    passed, lines = logged(landed, "crates", ["ssh", "leaf", f"bash -c {shlex.quote(command)}"], landed.tree)
    return passed, [x for x in lines if x.startswith(("GREW", "FAILED")) or "crates," in x] or lines


def commit_pending_rows(target):
    if not os.path.exists(PENDING_ROWS) or not ready.read(PENDING_ROWS):
        return
    target.need_clean()
    creep.add_rows(os.path.join(target.tree, creep.ACCOUNT), ready.read(PENDING_ROWS).splitlines())
    git("commit", "-m", batch.with_trailer("compile_speed.tsv: what the last landing cost"), creep.ACCOUNT, cwd=target.tree)
    os.remove(PENDING_ROWS)


def fuzz(landed, _):
    """Every fuzzer in every mode, always with new seeds. Not part of the check: what it finds is mostly older than the batch."""
    passed, lines = logged(landed, "fuzz", ["tools/fuzzall.sh", "-t", "5", "-j", "5", landed.commit], landed.tree)
    return passed, [x for x in lines if "programs compared" in x] or lines


def tidy(landed, _):
    jobs = [(f"tidy-{batch.HOST}", "tidy.py", {"DERUST_HOST": batch.HOST})] + [("macspace", "macspace.py", {})]
    done = [(name, *logged(landed, name, ["python3", f"tools/{tool}", "--go"], landed.tree, **more)) for name, tool, more in jobs]
    return all(passed for _, passed, _ in done), [f"{name}: {line}" for name, _, lines in done for line in lines[-1:]]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--batch", type=int, help="number of the batch; default: the newest open one")
    parser.add_argument("--mac", action="store_true", help="also the checks on this Mac, which take all its cores for some minutes, and FreeBSD, whose compiler is built here")
    commands = parser.add_subparsers(required=True)
    merging = commands.add_parser("merge")
    merging.add_argument("names", nargs="*")
    merging.set_defaults(function=merge)
    going = commands.add_parser("go")
    going.add_argument("--accept-worse", type=int, default=0, metavar="N", help="so many tests of rustc may get worse")
    going.add_argument("--anyway", metavar="REASON", help="land although the check failed or did not see the newest commits; what is broken gets mended next")
    going.add_argument("--skip-check", action="store_true", help="if exactly this commit has passed already")
    going.set_defaults(function=go)
    commands.add_parser("quick").set_defaults(function=quick)
    commands.add_parser("full").set_defaults(function=full)
    following = commands.add_parser("after")
    following.add_argument("before", metavar="BEFORE")
    following.set_defaults(function=after)
    args = parser.parse_args()
    try:
        args.function(args)
    except Failed as problem:
        sys.exit(f"landing.py: {problem}")


if __name__ == "__main__":
    main()
