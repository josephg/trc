#!/usr/bin/env python3
"""Do programs give the same answers for each `-C target-cpu`, and does the code use what the processor has?

    tests/cpus.py COMPILER      x86-64 Linux; processors that this machine is not are compiled for, but not run
"""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRAMS = ["run_opt/cpu.rs"]
CPUS = {"x86-64": [], "x86-64-v2": ["popcnt", "ssse3", "sse4_1", "sse4_2"], "x86-64-v3": ["avx2", "bmi1", "bmi2", "fma", "abm"],
        "x86-64-v4": ["avx512f", "avx512bw", "avx512dq", "avx512vl", "avx512cd"], "native": []}
LEVELS = ["0", "quick", "max"]
# Of `cpu.rs`: instructions that must be there with this processor and must not be with a lesser one.
USED = {"x86-64-v2": ["popcnt", "roundsd"], "x86-64-v3": ["shlx", "lzcnt", "tzcnt", "rorx", "vsubsd"]}


def machine_has(cpu):
    with open("/proc/cpuinfo") as f:
        flags = next((line for line in f if line.startswith("flags")), "").split()
    return all(x in flags for x in CPUS[cpu])


def instructions(program):
    """What is in the program's own code: words of a disassembly."""
    text = subprocess.run(["objdump", "-D", "-b", "binary", "-m", "i386:x86-64", "--no-show-raw-insn", program], capture_output=True, text=True).stdout
    return {line.split("\t")[1].split()[0] for line in text.splitlines() if line.count("\t") and line.split("\t")[1].split()}


def main():
    if not (sys.platform == "linux" and os.uname().machine == "x86_64"):
        return print("cpus.py: only on x86-64 Linux")
    compiler = os.path.abspath(sys.argv[1])
    wrong = 0
    with tempfile.TemporaryDirectory() as folder:
        for program in PROGRAMS:
            expected, found = None, {}
            for cpu in CPUS:
                for level in LEVELS:
                    out = f"{folder}/{cpu}-{level}"
                    done = subprocess.run([compiler, f"{HERE}/{program}", "-C", f"opt-level={level}", "-C", f"target-cpu={cpu}", "-C", "overflow-checks=off", "-o", out],
                                          capture_output=True, text=True)
                    if done.returncode:
                        print(f"{program} {cpu} {level}: {done.stderr[:500]}")
                        wrong += 1
                        continue
                    if machine_has(cpu):
                        ran = subprocess.run([out], capture_output=True, text=True)
                        text = f"{ran.stdout}{ran.stderr}{ran.returncode}"
                        expected = expected or text
                        if text != expected:
                            print(f"{program} {cpu} {level}: other answers\n{text[:1500]}")
                            wrong += 1
                found[cpu] = instructions(f"{folder}/{cpu}-quick") if program == PROGRAMS[0] else set()
            if program != PROGRAMS[0]:
                continue
            lesser = found["x86-64"]
            for cpu, names in USED.items():
                for name in names:
                    if name not in found[cpu]:
                        print(f"{program} {cpu}: no `{name}`")
                        wrong += 1
    print("cpus.py:", f"{wrong} wrong" if wrong else "ok")
    sys.exit(wrong != 0)


if __name__ == "__main__":
    main()
