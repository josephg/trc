#!/usr/bin/env python3
"""A compiler of ours at some commit, built once for all who want it.

    tools/built.py [COMMIT] [--profile iter|release]      on any machine with the repository: prints the path on the machine for tests
    tools/built.py KEY --here [--profile P] [--from DIR]  there: DIR has the sources, or it must be built already
        --inside   by a script that runs in `busy` already

default: HEAD, iter: -O2 in many units, 45 s, for tests. release: as `cargo build --release`, four minutes at one core.

They lie in /scratch/derust/built/KEY-PROFILE, KEY being eight digits of the commit: `derust`, and `log` with what cargo said. Who asks for one
that somebody builds waits for that. The last twenty that were asked for stay. Do not write there; set DERUST_CACHE, or its images go to ~/.cache.
"""
import argparse
import fcntl
import glob
import os
import re
import shutil
import subprocess
import sys
import time

HOST = os.environ.get("DERUST_HOST", "leaf")
STORE = "/scratch/derust/built"
OLD = os.path.expanduser("~/src/derust/target/builds")  # those of tools/leaf.sh, by twelve digits
BUSY = os.path.expanduser("~/src/derust/busy")
KEPT, ROOM = 20, 25 << 30  # so many, and bytes together
IN_USE = 3600  # seconds in which one that was asked for is not removed
MANY_UNITS = {"CARGO_PROFILE_ITER_CODEGEN_UNITS": "64", "CARGO_PROFILE_ITER_INCREMENTAL": "false"}


def remove(folder):
    """Several do this at the same time: only who gets the folder to rename removes it."""
    mine = f"{STORE}/.gone.{os.getpid()}.{os.path.basename(folder)}"
    try:
        os.rename(folder, mine)
    except FileNotFoundError:
        return  # another one has it
    shutil.rmtree(mine)


def forget_old():
    """Removes those that nobody has asked for lately."""
    found = sorted((d for d in glob.glob(f"{STORE}/*-*") if os.path.exists(f"{d}/derust")), key=lambda d: os.path.getmtime(d) if os.path.exists(d) else 0, reverse=True)
    together = 0
    for i, folder in enumerate(found):
        try:
            together += sum(file.stat().st_size for file in os.scandir(folder))
            age = time.time() - os.path.getmtime(folder)
        except FileNotFoundError:
            continue  # another one has removed it
        if (i >= KEPT or together > ROOM) and age > IN_USE:
            remove(folder)
    # Sources of a build that was ended.
    for folder in glob.glob(f"{STORE}/source.*"):
        if os.path.exists(folder) and time.time() - os.path.getmtime(folder) > 6 * IN_USE:
            remove(folder)


def keep(compiler, folder, said, put=shutil.copy2):
    """Puts it there as a whole: who looks without the lock sees none or a good one."""
    os.makedirs(folder, exist_ok=True)
    with open(f"{folder}/log", "w") as f:
        f.write(said)
    put(compiler, f"{folder}/derust.new")
    os.replace(f"{folder}/derust.new", f"{folder}/derust")


def build(source, profile, folder, inside):
    command = ["cargo", "build", "--profile", profile, "--offline"] if profile != "release" else ["cargo", "build", "--release", "--offline"]
    target = os.path.abspath(f"{source}/core/target")
    environment = {**os.environ, "RUSTUP_AUTO_INSTALL": "0", "CARGO_TARGET_DIR": target, **(MANY_UNITS if profile == "iter" else {})}
    if not inside and os.path.exists(BUSY):
        command = [BUSY, *command]
        environment.setdefault("TURN_NAME", f"compiler {os.path.basename(folder)}")
        environment["FIRST"] = "1"  # short, and others wait for it
    done = subprocess.run(command, cwd=f"{source}/core", env=environment, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    if done.returncode != 0:
        sys.exit(f"{done.stdout[-6000:]}\nbuilt.py: it does not compile")
    keep(f"{target}/{profile}/derust", folder, done.stdout, shutil.move)  # on the ZFS of leaf a copy of what was just linked once had only zeros behind its first megabyte


def here(key, profile, source=None, inside=False):
    """The path of the compiler, on this machine."""
    folder = f"{STORE}/{key}-{profile}"
    os.makedirs(STORE, exist_ok=True)
    with open(f"{STORE}/lock.{key}-{profile}", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not os.path.exists(f"{folder}/derust"):
            old = glob.glob(f"{OLD}/{key}????/core/target/release/derust") if profile == "release" else []
            if old:
                keep(old[0], folder, f"from {old[0]}\n")
            elif source:
                build(source, profile, folder, inside)
            else:
                return None
        os.utime(folder)
    forget_old()
    return f"{folder}/derust"


def from_repository(commit, profile):
    """Asks HOST for it, and sends the sources only if it has none."""
    git = lambda *words: subprocess.run(["git", *words], capture_output=True, text=True, check=True).stdout.strip()
    os.chdir(git("rev-parse", "--show-toplevel"))
    key = git("rev-parse", commit + "^{commit}")[:8]
    run = lambda more, **how: subprocess.run(["ssh", HOST, f"python3 {STORE}/built.py {key} --here --profile {profile} {more}"], stdout=subprocess.PIPE, text=True, **how)
    with open(__file__, "rb") as f:
        subprocess.run(["ssh", HOST, f"mkdir -p {STORE} && cat > {STORE}/built.new.{os.getpid()} && mv {STORE}/built.new.{os.getpid()} {STORE}/built.py"], stdin=f, check=True)
    found = run("")
    if found.returncode == 3:
        source = f"{STORE}/source.{key}.{os.getpid()}"
        archive = subprocess.Popen(["git", "archive", key, ".cargo", "core"], stdout=subprocess.PIPE)
        subprocess.run(["ssh", HOST, f"mkdir -p {source} && tar x -C {source}"], stdin=archive.stdout, check=True)
        try:
            found = run(f"--from {source}")
        finally:
            subprocess.run(["ssh", HOST, f"rm -r {source}"])
    if found.returncode != 0:
        sys.exit(found.stdout or f"built.py: {HOST} does not answer")
    return found.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("--profile", choices=("iter", "release"), default="iter")
    parser.add_argument("--here", action="store_true")
    parser.add_argument("--from", dest="source")
    parser.add_argument("--inside", action="store_true")
    args = parser.parse_args()
    if not args.here:
        print(from_repository(args.commit, args.profile))
        return
    if not re.fullmatch(r"[0-9a-f]{8}", args.commit):
        sys.exit("built.py: --here wants eight digits of the commit")
    path = here(args.commit, args.profile, args.source, args.inside)
    if not path:
        sys.exit(3)  # it is not there, and there is nothing to build it from
    print(path)


if __name__ == "__main__":
    main()
