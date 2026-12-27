#!/usr/bin/env python3
"""Do programs give the same answers for each `-C target-cpu`, and does the code use what the processor has?

    tests/cpus.py COMPILER      x86-64 Linux; processors that this machine is not are compiled for, but not run
"""
import concurrent.futures
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import vecfuzz  # noqa: E402  its tracer

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRAMS = ["run_opt/cpu.rs"]
PCLMUL = ["pclmulqdq", "aes"]
CPUS = {"x86-64": [], "x86-64-v2+": ["popcnt", "ssse3", "sse4_1", "sse4_2", *PCLMUL], "x86-64-v3+": ["avx2", "bmi1", "bmi2", "fma", "abm", *PCLMUL], "haswell": ["avx2", "bmi1", "bmi2", "fma", "abm", "pclmulqdq"], "x86-64-v2": ["popcnt", "ssse3", "sse4_1", "sse4_2"], "x86-64-v3": ["avx2", "bmi1", "bmi2", "fma", "abm"],
        "x86-64-v4": ["avx512f", "avx512bw", "avx512dq", "avx512vl", "avx512cd"], "native": []}
# Names of features, and those of /proc/cpuinfo.
FLAGS = {"avx": "avx", "avx2": "avx2", "fma": "fma", "bmi1": "bmi1", "bmi2": "bmi2", "lzcnt": "abm", "popcnt": "popcnt", "sse4.2": "sse4_2", "pclmulqdq": "pclmulqdq",
         "aes": "aes", "lahfsahf": "lahf_lm", "movbe": "movbe", "f16c": "f16c", "avx512f": "avx512f", "avx512vbmi2": "avx512_vbmi2", "gfni": "gfni"}
# For the tracer, which is slow: some of what the library and the generator have several ways for.
SHORT = """
use std::{collections::{BTreeMap, HashMap}, hint::black_box as b};
fn main() {
    let v: Vec<f64> = (0..b(9)).map(|i| (i as f64 * 1.7 - 3.0).floor().abs().sqrt()).collect();
    let mut w: Vec<u64> = (0..b(40u64)).map(|i| (i * 7919 % 41) << (i & 31)).collect();
    w.sort(); w.sort_unstable_by(|a, b| b.cmp(a));
    let bits: u32 = w.iter().map(|x| x.count_ones() + x.leading_zeros() + x.trailing_zeros() + x.rotate_left(b(5)) as u32 % 3).sum();
    let mut m = HashMap::new(); let mut t = BTreeMap::new();
    for x in &w { *m.entry(x % 5).or_insert(0) += 1; t.insert(x, x >> b(3)); }
    let text = format!("{:.3} {bits} {} {}", v.iter().sum::<f64>(), m.len(), t.len());
    println!("{text} {:?} {:?} {}", text.find("4"), text.to_uppercase().split(' ').last(), "1.5e3".parse::<f32>().unwrap());
    assert_eq!(vec![b(1u8); 100], [1; 100]);
    let _ = std::thread::spawn(move || v.len()).join();
}
"""
LEVELS = ["0", "quick", "max"]
# Of `cpu.rs`: instructions that must be there with this processor and must not be with a lesser one.
USED = {"x86-64-v2": ["popcnt", "roundsd"], "x86-64-v3": ["shlx", "lzcnt", "tzcnt", "rorx", "vsubsd"]}


with open("/proc/cpuinfo") as f:
    MACHINE = next((line for line in f if line.startswith("flags")), "").split()


def machine_flag(name):
    return name in MACHINE


def machine_has(cpu):
    return all(x in MACHINE for x in CPUS[cpu])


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
    # The levels with a `+` have what that of the same name lacks.
    def cfg(*options):
        return subprocess.run([compiler, "--print", "cfg", *options], capture_output=True, text=True).stdout

    for what, right in {
        "the default is x86-64-v3+": cfg() == cfg("-C", "target-cpu=x86-64-v3+") != cfg("-C", "target-cpu=x86-64"),
        "native is refused for another machine": "target_arch" not in cfg("--target", "wasm32-wasip1", "-C", "target-cpu=native"),
        "native has what cpuinfo says": all((f'"{ours}"' in cfg("-C", "target-cpu=native")) == machine_flag(theirs) for ours, theirs in FLAGS.items()),
        "v3+ has pclmulqdq": "pclmulqdq" in cfg("-C", "target-cpu=x86-64-v3+") and "pclmulqdq" not in cfg("-C", "target-cpu=x86-64-v3"),
        "v4+ has vbmi2": "avx512vbmi2" in cfg("-C", "target-cpu=x86-64-v4+") and "avx512vbmi2" not in cfg("-C", "target-cpu=x86-64-v4"),
        "a feature can be taken away": '"sse4.2"' not in cfg("-C", "target-cpu=x86-64-v2", "-C", "target-feature=-sse4.2") and '"popcnt"' in cfg("-C", "target-cpu=x86-64-v2", "-C", "target-feature=-sse4.2"),
        "tremont has no avx": '"avx"' not in cfg("-C", "target-cpu=tremont"),
    }.items():
        if not right:
            print("not so:", what)
            wrong += 1
    # A program for x86-64 comes to no instruction of AVX or BMI2, neither in its own code nor in that of the library. This looks at
    # each instruction that is executed; one for v3+ shows that it would see them.
    with tempfile.TemporaryDirectory() as folder:
        folder = os.path.realpath(folder)
        trace = f"{folder}/trace"
        with open(f"{trace}.c", "w") as f:
            f.write(vecfuzz.TRACER)
        subprocess.run(["cc", "-O1", "-w", "-D_GNU_SOURCE", "-include", "signal.h", f"{trace}.c", "-o", trace], check=True)
        with open(f"{folder}/p.rs", "w") as f:
            f.write(SHORT)

        def fault(case):
            cpu, right, level, panic = case
            out = f"{folder}/{cpu}-{level}-{panic}"
            subprocess.run([compiler, f"{folder}/p.rs", "-C", f"opt-level={level}", "-C", f"target-cpu={cpu}", "-C", f"panic={panic}", "-o", out], check=True)
            code = subprocess.run([trace, out], capture_output=True, text=True, timeout=60)
            if code.returncode != right:
                return f"for {cpu}, opt-level={level}, panic={panic}: the tracer says {code.returncode} and not {right}: {code.stderr[:200]}"

        cases = [(*cpu, level, panic) for cpu in [("x86-64", 0), ("x86-64-v3+", 9)] for level in LEVELS for panic in ["unwind", "abort"]]
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            for text in filter(None, pool.map(fault, cases if machine_has("x86-64-v3") else [])):
                print(text)
                wrong += 1
    # Cargo asks `--print cfg` which dependencies a crate needs, and the crate asks `cfg!`: the answers have to be the same.
    with open(f"{HERE}/../core/src/target_features.txt") as f:
        names = sorted({line.split()[1] for line in f if line.startswith("x ")})
    with tempfile.TemporaryDirectory() as folder:
        with open(f"{folder}/c.rs", "w") as f:
            f.write("#![allow(unexpected_cfgs)]\nfn main() {\n" + "".join(f'    if cfg!(target_feature = "{n}") {{ println!("{n}"); }}\n' for n in names) + "}\n")
        for options in [[], ["-C", "target-cpu=x86-64"], ["-C", "target-cpu=x86-64-v2"], ["-C", "target-cpu=x86-64-v3"], ["-C", "target-cpu=native"], ["-C", "target-feature=+aes,-sse3"]]:
            subprocess.run([compiler, f"{folder}/c.rs", *options, "-o", f"{folder}/c"], check=True, capture_output=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
            crate = set(subprocess.run([f"{folder}/c"], capture_output=True, text=True).stdout.split())
            asked = ["-", "--crate-name", "___", "--print=file-names", *options, "--crate-type", "bin", "--print=cfg"]
            for how in (["--print", "cfg", *options], asked):
                said = subprocess.run([compiler, *how], capture_output=True, text=True, stdin=subprocess.DEVNULL).stdout
                cargo = {n for n in names if f'target_feature="{n}"' in said.splitlines()}
                if cargo != crate or not crate:
                    print(f"{' '.join(options) or 'no option'}: --print cfg and cfg! differ in {sorted(cargo ^ crate)}")
                    wrong += 1
    # Code of the library is the same whether it comes from its image or is made with the program.
    with tempfile.TemporaryDirectory() as folder:
        for cpu in ["x86-64", "x86-64-v2", "x86-64-v3+", "native"]:
            for program in [*PROGRAMS, "core/25_intrinsics.rs"]:
                made = []
                for more in [[], ["--no-precompiled"]]:
                    subprocess.run([compiler, f"{HERE}/{program}", "-O", "-C", f"target-cpu={cpu}", *more, "-o", f"{folder}/p"], capture_output=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
                    with open(f"{folder}/p", "rb") as f:
                        made.append(f.read())
                    os.remove(f"{folder}/p")
                if made[0] != made[1]:
                    print(f"{program} {cpu}: other bytes without the code of the images")
                    wrong += 1
    print("cpus.py:", f"{wrong} wrong" if wrong else "ok")
    sys.exit(wrong != 0)


if __name__ == "__main__":
    main()
