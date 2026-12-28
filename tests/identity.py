#!/usr/bin/env python3
"""tests/identity.py: a changed letter in any source file of the compiler changes its identity (`DERUST_ID`, core/build.rs), without which two compilers could take
each other's images of the library. Runs the build script on a copy of core/, once for each file."""
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def sources():
    """The files of core/, but for hidden ones and what cargo makes."""
    found = []
    for folder, inner, names in os.walk(f"{ROOT}/core"):
        inner[:] = [d for d in inner if d != "target" and not d.startswith(".")]
        found += [os.path.relpath(os.path.join(folder, name), ROOT) for name in names if not name.startswith(".")]
    return sorted(found)


def main():
    files = sources()
    with tempfile.TemporaryDirectory() as folder:
        for f in files + ["core/one/more/folder/new.rs"]:
            os.makedirs(os.path.dirname(f"{folder}/{f}"), exist_ok=True)
            if os.path.exists(f"{ROOT}/{f}"):
                shutil.copy(f"{ROOT}/{f}", f"{folder}/{f}")
        os.makedirs(f"{folder}/core/target")
        script = f"{folder}/script"
        subprocess.run(["rustc", "-O", "--edition", "2021", f"{ROOT}/core/build.rs", "-o", script], check=True)

        def identity():
            done = subprocess.run([script], cwd=f"{folder}/core", env=dict(os.environ, RUSTC="rustc", OUT_DIR=folder), capture_output=True, text=True, check=True)
            return re.search(r"DERUST_ID=(\d+)", done.stdout)[1]

        def with_letter(f):
            with open(f"{folder}/{f}", "r+b") as file:
                was = file.read()
                file.seek(0)
                file.write(b"/" + was[1:] if was[:1] != b"/" else b"#" + was[1:])
            found = identity()
            with open(f"{folder}/{f}", "wb") as file:
                file.write(was)
            return found

        first = identity()
        open(f"{folder}/core/one/more/folder/new.rs", "w").write("x")
        faults = [] if identity() != first else ["a new file in a new folder"]
        first = identity()
        # What cargo makes there is no source.
        open(f"{folder}/core/target/made", "w").write("x")
        faults += [] if identity() == first else ["target/ counts"]
        faults += [f for f in files + ["core/one/more/folder/new.rs"] if with_letter(f) == first]
        faults += [] if identity() == first else ["the same files give another identity"]
    for f in faults:
        print("FAILED:", f)
    print(f"identity: {len(files) + 1} files, {len(faults)} faults")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
