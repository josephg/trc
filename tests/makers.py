#!/usr/bin/env python3
"""tests/makers.py COMPILER [ARGS..]: compilers that start at once, on the same crates, make each image of these only once.

And a program on many crates that do not stand in one row gives back what it needed to join them.

cargo starts all tests of a crate at the same time. Each of them made the same images, so that a program without any text took 1.3 s of processor time."""
import os
import subprocess
import sys
import tempfile

CRATES = 6
AT_ONCE = 6
LAYERS = 14  # of 10 crates
MOST_MAPPINGS = 10_000  # of the 65530 that Linux allows a process
MADE = "image opened"  # what the compiler says for each image that it made, if SUBT is set
LIBRARY = "".join(f"pub struct S{i}(pub u32); impl Clone for S{i} {{ fn clone(&self) -> Self {{ S{i}(self.0) }} }}\n" for i in range(2000))


def start(folder, compiler, number):
    externs = [x for i in range(CRATES) for x in ("--extern", f"crate{i}=libcrate{i}.rlib")]
    command = [*compiler, "main.rs", *externs, "-o", f"program{number}"]
    return subprocess.Popen(command, cwd=folder, env={**os.environ, "SUBT": "1"}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")


def makers(folder, compiler, kill):
    """How many images were made by compilers that all start now; with `kill` the first of them is ended when it has made one."""
    for name in os.listdir(folder):
        if name.startswith("derust-set-"):
            os.remove(os.path.join(folder, name))
    if kill:
        first = start(folder, compiler, "killed")
        while MADE not in first.stdout.readline():
            if first.poll() is not None:
                sys.exit("FAIL: the first compiler has made nothing")
        running = [start(folder, compiler, i) for i in range(AT_ONCE)]
        first.kill()
        first.communicate()
    else:
        running = [start(folder, compiler, i) for i in range(AT_ONCE)]
    said = [program.communicate(timeout=60)[0] for program in running]
    if any(program.returncode for program in running):
        sys.exit("FAIL: " + max(said, key=len)[-1000:])
    left = [name for name in os.listdir(folder) if name.endswith(".lock")]
    if left and not kill:  # one that is killed may leave its own, which harms nobody
        sys.exit(f"FAIL: {left} stay")
    return sum(text.count(MADE) for text in said)


def mappings(program):
    """How many `program` has now, where the system says it."""
    try:
        with open(f"/proc/{program.pid}/maps") as file:
            return sum(1 for _ in file)
    except OSError:
        return 0


def many_crates(folder, compiler):
    """Each crate uses three of the layer below it, the program all of the last layer: nearly every crate is compiled once more to join them.
    Beyond a hundred crates the memory for that was not given back, until the system gave no more."""
    os.mkdir(f"{folder}/many")

    def compile_one(name, text, used, *options):
        with open(f"{folder}/many/{name}.rs", "w") as file:
            file.write(text)
        externs = [x for i in used for x in ("--extern", f"c{i}=many/libc{i}.rlib")]
        command = [*compiler, f"many/{name}.rs", *externs, "-L", "dependency=many", "--out-dir", "many", *options]
        return subprocess.Popen(command, cwd=folder, stderr=subprocess.PIPE, text=True, errors="replace")

    for i in range(LAYERS * 10):
        below = i // 10 * 10 - 10
        used = [below + (i + k) % 10 for k in (0, 3, 7)] if i >= 10 else []
        text = "pub fn sum() -> u32 { 1" + "".join(f" + c{u}::sum() % 7" for u in used) + " }"
        library = compile_one(f"c{i}", text, used, "--crate-type", "rlib")
        said = library.communicate(timeout=60)[1]
        if library.returncode:
            sys.exit("FAIL: " + said[-1000:])
    last = range(LAYERS * 10 - 10, LAYERS * 10)
    program = compile_one("main", "fn main() { assert!(" + " + ".join(f"c{i}::sum()" for i in last) + " > 0); }", last)
    most = 0
    while program.poll() is None:
        most = max(most, mappings(program))
    good = program.returncode == 0 and most < MOST_MAPPINGS
    print(f"{'ok' if good else 'FAIL'}: a program on {LAYERS * 10} crates in layers, {most} mappings at once", program.stderr.read()[-1000:])
    return good


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        with open(f"{folder}/main.rs", "w") as file:
            file.write("fn main() {}")
        for i in range(CRATES):
            with open(f"{folder}/crate{i}.rs", "w") as file:
                file.write(LIBRARY)
            subprocess.run([*compiler, f"crate{i}.rs", "--crate-type", "rlib", "--out-dir", "."], cwd=folder, check=True)
        together = makers(folder, compiler, kill=False)
        after_one_that_died = makers(folder, compiler, kill=True)
        gives_back = many_crates(folder, compiler)
    good = together == CRATES - 1 and after_one_that_died < CRATES
    print(f"{'ok' if good else 'FAIL'}: {AT_ONCE} compilers at once made {together} images of {CRATES - 1}, and {after_one_that_died} after one that was killed")
    sys.exit(not (good and gives_back))


if __name__ == "__main__":
    main()
