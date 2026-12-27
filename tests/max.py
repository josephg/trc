#!/usr/bin/env python3
"""tests/max.py COMPILER [--abort] [FILE..]: each program through the generator of `quick` and through the pipeline of `max`; both have to do the same.

Without files: all of tests/run* and tests/unwind. Says which differ, and what the pipeline still hands back. For x86-64."""
import collections
import concurrent.futures
import glob
import os
import re
import resource
import subprocess
import sys
import tempfile

COMMON = ["-O", "--edition", "2021", "-A", "warnings"]
WAYS = {"quick": [], "max": ["-C", "opt=+pipeline"]}
# What differs from run to run: addresses, thread ids, times, folders. And frames of a backtrace: more is taken in.
CHANGES = re.compile(rb"(?m)^ +\d+: .*\n?|0x[0-9a-f]+|\(\d+\)|[0-9.]+(?:ms|us|s)\b|/[^ ]*/")
SECONDS = 20


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (SECONDS, SECONDS))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def run(words, folder):
    environment = {**os.environ, "RUSTC_BOOTSTRAP": "1", "MAX_STATS": "1"}
    try:
        done = subprocess.run(words, capture_output=True, timeout=3 * SECONDS, env=environment, cwd=folder, stdin=subprocess.DEVNULL, preexec_fn=limits)
    except subprocess.TimeoutExpired:
        return "timeout", b"", b""
    return done.returncode, done.stdout, done.stderr


def compare(compiler, path):
    """What the program did each way, and what the compiler said about the pipeline."""
    did, said = {}, ""
    with tempfile.TemporaryDirectory(prefix="max") as folder:
        for way, words in WAYS.items():
            # The same name both ways, as a program may tell it.
            os.mkdir(f"{folder}/{way}")
            program = f"{folder}/{way}/program"
            code, _, errors = run([compiler, *COMMON, *words, path, "-o", program], folder)
            if code != 0:
                did[way] = ("compile", code, errors[-600:] if way == "max" else b"")
                continue
            if way == "max":
                said = errors.decode(errors="replace")
                # Made once more it is the same to the last byte, whichever thread made what: else a mistake shows only now and then.
                run([compiler, *COMMON, *words, path, "-o", f"{program}2"], folder)
                with open(program, "rb") as one, open(f"{program}2", "rb") as other:
                    if one.read() != other.read():
                        did[way] = ("another program each time", b"", b"")
                        continue
            code, out, errors = run([program], folder)
            did[way] = (code, out, CHANGES.sub(b"", errors))
    return did, said


def main():
    if "--abort" in sys.argv:
        sys.argv.remove("--abort")
        COMMON.extend(["-C", "panic=abort"])
    compiler, files = os.path.abspath(sys.argv[1]), [os.path.abspath(f) for f in sys.argv[2:]]
    files = files or sorted(os.path.abspath(f) for f in glob.glob("tests/run*/*.rs") + glob.glob("tests/unwind/*.rs"))
    different, unmade, made = 0, 0, [0, 0]
    back = collections.defaultdict(lambda: [0, 0])
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("JOBS", "8"))) as pool:
        for path, (did, said) in zip(files, pool.map(lambda f: compare(compiler, f), files)):
            for bodies, instructions, why in re.findall(r"^max: (?:handed back )?(\d+) bodies, (\d+) instructions(?:: (.*))?$", said, re.M):
                count = back[why] if why else made
                count[0] += int(bodies)
                count[1] += int(instructions)
            if did["quick"][0] == "compile":
                unmade += 1
            elif did["quick"] != did["max"]:
                different += 1
                print(f"DIFFERENT {os.path.relpath(path)}")
                for way, (code, out, errors) in did.items():
                    print(f"    {way}: {code} {out[-150:]} {errors[-300:]}")
    print(f"tests/max.py: {len(files) - unmade - different} of {len(files) - unmade} programs do the same, {unmade} are not made by quick either")
    print(f"  made: {made[0]} bodies, {made[1]} instructions")
    for why, (bodies, instructions) in sorted(back.items(), key=lambda x: -x[1][1]):
        print(f"  handed back: {bodies} bodies, {instructions} instructions: {why}")
    sys.exit(different != 0)


if __name__ == "__main__":
    main()
