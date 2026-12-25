#!/usr/bin/python3
"""nightly.py LAB WHICH STEP.. : everything that the lab compares with rustc, by one version of rustc. To run again with a later nightly.

LAB     the folder with lab/ (the built polab), big/project/Cargo.lock and tests/ (rustc's tests/ui, from `nightly_tests.py`)
WHICH   `stable`, the installed 1.100, or a date such as 2026-12-24. That nightly goes into LAB/rustup, away from the toolchains of the user.
STEP    crates, ui, hard, big: facts by this version, in LAB/versions/WHICH; old: the errors of all tests of 1.100.1 with -Zpolonius=off; packs: crates, ui, hard packed again from the same facts; check: the solver against these facts;
        compare: this version against `stable`: which verdicts differ
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
CRATES = "../bck-research/crates"


class Version:
    def __init__(self, lab, which):
        self.lab, self.which = os.path.abspath(lab), which
        self.out = f"{self.lab}/versions/{which}"
        self.polab = f"{self.lab}/lab/target/release/polab"
        self.env = {**os.environ, "RUSTUP_AUTO_INSTALL": "0"}
        os.makedirs(self.out, exist_ok=True)
        if which != "stable":
            self.use_nightly(f"nightly-{which}")

    def use_nightly(self, toolchain):
        self.env.update(RUSTUP_HOME=f"{self.lab}/rustup", RUSTUP_TOOLCHAIN=toolchain)
        if self.run(["rustc", "-vV"], quiet=True).returncode:
            # The network is asked for this one toolchain only.
            home = {**self.env, "CARGO_HOME": f"{self.lab}/cargo-home"}
            home.pop("RUSTUP_TOOLCHAIN")
            subprocess.run(["rustup", "toolchain", "install", toolchain, "--profile", "minimal", "--no-self-update"], env=home, check=True)

    def run(self, cmd, quiet=False, env=None):
        return subprocess.run(cmd, cwd=self.lab, env={**self.env, **(env or {})}, capture_output=quiet, text=True)

    def script(self, name, *args, env=None):
        self.run([sys.executable, f"{HERE}/{name}", *args], env=env)

    def pack(self, name, folder):
        dirs = sorted(f"{folder}/{d}" for d in os.listdir(folder) if os.path.isdir(f"{folder}/{d}"))
        self.run([self.polab, "pack", f"{self.out}/{name}.pol", *dirs])

    def crates(self):
        top = os.path.abspath(f"{self.lab}/{CRATES}")
        names = [c.rsplit("-", 1)[0] for c in os.listdir(f"{self.lab}/crates")]
        self.script("crate_facts.py", top, f"{self.out}/crates", *names)
        self.pack("crates", f"{self.out}/crates")

    def ui(self):
        self.script("ui_facts.py", f"{self.lab}/tests", f"{self.out}/ui", ".")
        self.pack("ui", f"{self.out}/ui")

    def hard(self):
        self.script("hard.py", f"{self.out}/hard")
        self.pack("hard", f"{self.out}/hard/facts")

    def big(self):
        project = f"{self.out}/big/project"
        os.makedirs(project, exist_ok=True)
        self.run(["cp", f"{self.lab}/big/project/Cargo.lock", project])
        self.script("big_facts.py", self.lab, env={"OUT": f"{self.out}/big"})

    def old(self):
        """The tests of 1.100.1 by NLL's rules: what the switch has to answer."""
        self.script("old_tests.py", f"{self.lab}/tests-1.100.1", f"{self.out}/old.json")

    def packs(self):
        """Packs the facts that are there again, after a change of pack.rs."""
        self.pack("crates", f"{self.out}/crates")
        self.pack("ui", f"{self.out}/ui")
        self.pack("hard", f"{self.out}/hard/facts")

    def packed(self):
        big = sorted(f"{self.out}/big/{f}" for f in os.listdir(f"{self.out}/big") if f.endswith(".pol")) if os.path.isdir(f"{self.out}/big") else []
        return [p for p in [f"{self.out}/{n}.pol" for n in ["crates", "ui", "hard"]] + big if os.path.exists(p)]

    def check(self):
        for f in self.packed():
            print(f"== {os.path.basename(f)}", flush=True)
            self.run([self.polab, "check", f])
        if os.path.exists(f"{self.out}/ui.pol"):
            self.run([self.polab, "errors", f"{self.out}/ui.pol"])

    def compare(self):
        stable = Version(self.lab, "stable")
        if os.path.exists(f"{self.out}/old.json"):
            self.script("old_tests.py", "--differ", f"{stable.out}/old.json", f"{self.out}/old.json")
        for f in self.packed():
            old = f.replace(self.out, stable.out)
            if os.path.exists(old):
                print(f"== {os.path.basename(f)}", flush=True)
                self.run([self.polab, "compare", old, f])
        if os.path.isdir(f"{self.out}/ui") and os.path.isdir(f"{stable.out}/ui"):
            self.printed(stable)

    def printed(self, stable):
        """Tests whose printed errors about loans are at other lines than with 1.100."""
        read = lambda out, test, mode: sorted(l.split()[1] for l in open(f"{out}/ui/{test}/errors") if l.startswith(mode))
        for mode in ["off", "next"]:
            differ = 0
            for test in sorted(os.listdir(f"{self.out}/ui")):
                old, new = (read(out, test, mode) for out in [stable.out, self.out])
                if old != new:
                    differ += 1
                    print(f"printed, {mode}: {test} stable {old} here {new}")
            print(f"-Zpolonius={mode}: {differ} tests with other errors about loans")


def main():
    lab, which, *steps = sys.argv[1:]
    version = Version(lab, which)
    version.run(["rustc", "-V"])
    sys.stdout.flush()
    for step in steps:
        getattr(version, step)()


main()
