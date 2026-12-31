#!/usr/bin/env python3
"""What tools/ready.sh --push does: merges origin/main into this tree, tests that, and pushes it to main. One tree at a time.

The turn is a lock of the system on queue/data/push.lock, which only this process holds: when it ends, in whatever way, the turn is
free. The file also says who has it, for those who wait. If somebody has pushed past the turn, all begins again; nothing is forced."""
import fcntl
import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TURN = os.environ.get("TURN", os.path.expanduser("~/src/derust/queue/data/push.lock"))


def git(*arguments):
    done = subprocess.run(["git", *arguments], cwd=ROOT, capture_output=True, text=True)
    return done.returncode, (done.stdout + done.stderr).strip()


def take_turn():
    """The open file: Python does not hand it on to what this process starts."""
    turn = open(TURN, "a+")
    told = None
    while True:
        try:
            fcntl.flock(turn, fcntl.LOCK_EX | fcntl.LOCK_NB)
            break
        except BlockingIOError:
            turn.seek(0)
            who = turn.read().strip() or "somebody"
            if who != told:
                print(f"ready.sh: waits for the turn of {who}", flush=True)
                told = who
            time.sleep(2)
    turn.truncate(0)
    branch = git("branch", "--show-current")[1]
    turn.write(f"{os.environ.get('Q_AGENT') or branch}, {ROOT}, process {os.getpid()}, since {time.strftime('%H:%M')}\n")
    turn.flush()
    return turn


def main():
    if git("diff", "--quiet", "HEAD")[0]:
        sys.exit("ready.sh: there are changes that are not committed")
    turn = take_turn()
    while True:
        for step in (["fetch", "--quiet", "origin", "main"], ["merge", "--quiet", "--no-edit", "origin/main"]):
            code, said = git(*step)
            if code:
                sys.exit(f"ready.sh: git {step[0]} needs you: {said}")
        # The tree is tested as it lies there, so what came into it while this waited would be tested, but not pushed.
        if git("diff", "--quiet", "HEAD")[0]:
            sys.exit("ready.sh: there are changes that are not committed")
        if subprocess.run([sys.executable, f"{ROOT}/tools/idiom.py", "--new", "origin/main", "HEAD"]).returncode:
            sys.exit("ready.sh: nothing was pushed: there is more of what instructions/RUST.md wants less of (a commit can say why, see tools/idiom.py)")
        tested = git("rev-parse", "HEAD")[1]
        if subprocess.run([f"{ROOT}/tools/ready.sh"]).returncode:
            sys.exit("ready.sh: nothing was pushed")
        code, said = git("push", "origin", f"{tested}:main")
        if not code:
            break
        git("fetch", "--quiet", "origin", "main")
        if not git("merge-base", "--is-ancestor", "origin/main", tested)[0]:
            sys.exit(f"ready.sh: main has not moved, and the push failed all the same: {said}")
        print("ready.sh: somebody has pushed without a turn; merges and tests again", flush=True)
    print(f"on main: {tested}")
    turn.close()


if __name__ == "__main__":
    main()
