"""What the other tools need of LLVM 20 (Linux): text and machine code of instructions, and llvm-mca over many loops at once."""
import re
import subprocess

FEATURES = "-mattr=+avx512f,+avx512vl,+avx512bw,+avx512dq,+avx512vbmi,+avx512vbmi2,+avx512cd,+gfni,+vaes,+vpclmulqdq"
MARK = "\tud2"


def run(command, text=""):
    return subprocess.run(command, input=text, capture_output=True, text=True).stdout


def assemble(texts):
    """Machine code in hexadecimal, for each instruction. A jump has 0 for how far it goes."""
    out = run(["llvm-mc-20", "-triple=x86_64", "-show-encoding"], "\n".join(texts) + "\n")
    found = [re.sub(r"'?[A-Z]'?", "00", code) for code in re.findall(r"# encoding: \[([^\]]*)\]", out)]
    if len(found) != len(texts):
        raise SystemExit(f"llvm-mc-20 assembled {len(found)} of {len(texts)} instructions")
    return ["".join(x.strip().removeprefix("0x") for x in code.split(",")) for code in found]


def disassemble(codes):
    """The text of each instruction, None where LLVM has none."""
    if not codes:
        return []
    lines = "".join(" ".join("0x" + x[n:n + 2] for n in range(0, len(x), 2)) + " 0x0f 0x0b\n" for x in codes)
    out = run(["llvm-mc-20", "-triple=x86_64", FEATURES, "-disassemble"], lines)
    groups = [x.strip("\n").split("\n") for x in out.split("\t.text\n")[-1].split(MARK + "\n")][:-1]
    if len(groups) == len(codes):
        return [x[0].partition("#")[0].strip() if len(x) == 1 else None for x in groups]  # Behind `#` it explains shuffles.
    if len(codes) == 1:
        return [None]
    half = len(codes) // 2
    return disassemble(codes[:half]) + disassemble(codes[half:])


def mca(loops, cpu, iterations):
    """The cycles of so many rounds of each loop. `loops`: by name, lists of texts."""
    names = list(loops)
    text = "".join(f"# LLVM-MCA-BEGIN r{n}\n" + "\n".join(loops[name]) + "\n# LLVM-MCA-END\n" for n, name in enumerate(names))
    done = subprocess.run(["llvm-mca-20", "-mtriple=x86_64", f"-mcpu={cpu}", f"-iterations={iterations}", "-all-views=false", "-summary-view"],
                          input=text, capture_output=True, text=True)
    found = {}
    for part in done.stdout.split("Code Region - r")[1:]:
        cycles = re.search(r"Total Cycles: +(\d+)", part)
        found[names[int(part.split("\n")[0])]] = int(cycles[1])
    if len(names) == 1 and "Total Cycles" in done.stdout:  # With one region it has no name.
        found[names[0]] = int(re.search(r"Total Cycles: +(\d+)", done.stdout)[1])
    if len(found) != len(names):
        if len(names) == 1:
            return {}  # Something in it is not known to LLVM, or not for this processor.
        half = len(names) // 2
        return mca({x: loops[x] for x in names[:half]}, cpu, iterations) | mca({x: loops[x] for x in names[half:]}, cpu, iterations)
    return found


def read_loops(path):
    """Loops of a file: `NAME HEX.HEX..` in each line, or, of a file `.s`, instructions under a line `## NAME`.
    By name, the codes of the instructions."""
    if not path.endswith(".s"):
        return {name: code.split(".") for name, code in (line.split() for line in open(path) if not line.startswith("#"))}
    texts, name = {}, None
    for line in open(path):
        if line.startswith("## "):
            name = line[3:].strip()
            texts[name] = []
        elif line.strip() and not line.startswith("#"):
            texts[name].append(line.strip())
    codes = iter(assemble([x for some in texts.values() for x in some]))
    return {name: [next(codes) for _ in some] for name, some in texts.items()}
