#!/usr/bin/env python3
"""invariants.py COMPILER [--rustc] [--full] [--write] [NAME ..] : the smallest programs on both sides of each rule of the borrow checker.

tests/invariants/NAME.txt has one program in each line, behind what rustc says of it: `ok`, or the codes of its errors, or their first words if they
have none. The lines from `#head` on stand before each program of the file, and `#EDITION` before a program is its edition, else that is 2024.
Where we say something else, the line has ` BUT ` and what we say. So a change is seen in both directions: one that is right now loses its BUT.
--rustc asks rustc for its answers instead of COMPILER and writes them down; --write writes down ours.
--full: with -C borrowck=full, where no quick path clears a body. The answers must be the same."""
import concurrent.futures, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import borrowcheck
from rustversion import VERSION


def answer(command):
    """What is said: `ok`, or the codes of the errors in order."""
    done = subprocess.run(["bash", "-c", 'ulimit -t 30; exec "$@"', "x", *command], capture_output=True, text=True, errors="replace",
                          stdin=subprocess.DEVNULL)
    said = []
    for line in done.stderr.split("\n"):
        code = re.match(r"error\[(E\d+)\]", line)
        if code:
            said.append(code[1])
        elif line.startswith("error: ") and "aborting due" not in line and "could not compile" not in line:
            said.append("-".join(re.sub(r"[^\w ]", "", line[7:]).split()[:9]))
    if done.returncode == 0:
        return "ok"
    return ",".join(sorted(said)) or f"exit-{done.returncode}"


def programs(name):
    """The lines of a file, and which of them are programs: number, edition, text of the head, rustc's answer, ours, program."""
    lines = open(os.path.join(HERE, "invariants", name + ".txt")).read().split("\n")
    head, found, in_head = [], [], False
    for i, line in enumerate(lines):
        if line == "#head":
            head, in_head = [], True
        elif line == "#end":
            in_head = False
        elif in_head:
            head.append(line)
        elif line and not line.startswith("# "):
            m = re.match(r"(\S+)(?: BUT (\S+))?: (?:#(\d+) )?(.*)$", line)
            assert m, f"{name}: line {i + 1} has no answer"
            found.append((i, m[3] or "2024", "\n".join(head), m[1], m[2] or m[1], m[4]))
    return lines, found


def main():
    args = [a for a in sys.argv[2:] if not a.startswith("--")]
    ask_rustc, write = "--rustc" in sys.argv, "--write" in sys.argv
    if not ask_rustc:
        borrowcheck.or_not_run()
    how = ["-C", "borrowck=full"] if "--full" in sys.argv else []
    names = args or sorted(f[:-4] for f in os.listdir(os.path.join(HERE, "invariants")) if f.endswith(".txt"))
    wrong = total = differ = 0
    if ask_rustc:
        os.environ["RUSTUP_TOOLCHAIN"] = VERSION
        version = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout
        if f" {VERSION} " not in version:
            sys.exit(f"needs rustc {VERSION}, not {version.strip()}")
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as pool:
        def look(job):
            name, (i, edition, head, *_, text) = job
            path = os.path.join(tmp, f"{name}{i}.rs")
            open(path, "w").write(f"{head}\n{text}\n")
            if ask_rustc:
                return answer(["rustc", "--edition=" + edition, "--emit=metadata", "-o", path + ".m", path])
            return answer([os.path.abspath(sys.argv[1]), "--edition=" + edition, *how, path, "-o", path + ".o"])

        for name in names:
            lines, found = programs(name)
            for (i, edition, _, theirs, ours, text), said in zip(found, pool.map(look, [(name, p) for p in found])):
                total += 1
                differ += said != (ours if ask_rustc else theirs)
                if said == (theirs if ask_rustc else ours):
                    continue
                wrong += 1
                print(f"{name}:{i + 1}: {'rustc says' if ask_rustc else 'we say'} {said}, not {theirs if ask_rustc else ours}: {text[:200]}")
                theirs, ours = (said, ours) if ask_rustc else (theirs, said)
                but = "" if ours == theirs else f" BUT {ours}"
                lines[i] = f"{theirs}{but}: {'' if edition == '2024' else '#' + edition + ' '}{text}"
            if write:
                open(os.path.join(HERE, "invariants", name + ".txt"), "w").write("\n".join(lines))
    print(f"{total} programs, {wrong} with another answer than written; we differ from rustc in {differ}")
    sys.exit(wrong != 0 and not write)


if __name__ == "__main__":
    main()
