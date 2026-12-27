#!/usr/bin/env python3
"""Makes mca/data/*.txt of LLVM's descriptions of x86: how instructions are encoded, and what they cost on each processor.

    mca/tools/tables.py FOLDER       writes mca/data; FOLDER has subtarget.inc, instrinfo.inc and x86.json

These three are made of LLVM's sources (tag llvmorg-20.1.2, in the folder llvm/) by llvm-tblgen of the same version:

    X="-I include -I lib/Target/X86 lib/Target/X86/X86.td"
    llvm-tblgen -gen-subtarget $X -o subtarget.inc
    llvm-tblgen -gen-instr-info $X -o instrinfo.inc
    llvm-tblgen --dump-json $X -o x86.json

What it writes is LLVM's, under the Apache License v2.0 with LLVM Exceptions: see LICENSE-LLVM.txt and NOTICE."""
import json
import os
import re
import sys

DATA = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data")
CPUS = {"haswell": "Haswell", "skylake": "SkylakeClient", "icelake-client": "IceLake", "alderlake": "AlderlakeP",
        "znver2": "Znver2", "znver3": "Znver3", "znver4": "Znver4"}
# From these src/model.rs learns what loads cost.
NAMED = ["MOV64rm", "VMOVUPSrm", "VMOVUPSYrm", "ADD64rm", "VPADDDrm", "VPADDDYrm"]
HEAD = """# Made by tools/tables.py of LLVM 20.1.2, llvm/lib/Target/X86. Do not edit.
# Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
# SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
"""
CONDITIONS = "O NO B AE E NE BE A S NS P NP L GE LE G".split()
MAPS = {0: "1", 1: "0f", 2: "0f38", 3: "0f3a", 9: "5", 10: "6"}
PREFIXES = {0: "-", 1: "66", 2: "f3", 3: "f2", 4: "none"}
IMMEDIATES = {"Imm8": 1, "Imm8PCRel": 1, "Imm16": 2, "Imm16PCRel": 2, "Imm32": 4, "Imm32PCRel": 4, "Imm32S": 4, "Imm64": 8}
# Instructions of APX, which has registers and an encoding of its own, and those that none of the processors has.
NOT_HERE = re.compile("HasFP16|HasAVX10_2|HasAMX|Not64BitMode|In32BitMode|In16BitMode|HasNDD|HasNF$|HasEGPR|HasCCMP|HasPush2|HasPPX|HasCF|HasZU|HasMOVRS")
REGISTERS = [(r"GR8", "r8"), (r"GR16", "r16"), (r"GR32", "r32"), (r"GR64", "r64"), (r"(VR128|FR16|FR32|FR64|FR128)", "xmm"),
             (r"VR256", "ymm"), (r"VR512", "zmm"), (r"VK\d+(WM)?$", "k"), (r"VR64$", "mm"), (r"RST", "st"),
             (r"SEGMENT_REG", "seg"), (r"CONTROL_REG", "cr"), (r"DEBUG_REG", "dr")]
SKIPPED_REGISTERS = {"TMMCFG", "FS_BASE", "GS_BASE", "RFLAGS"}


def number(bits):
    return sum(bit << n for n, bit in enumerate(bits))


class Unknown(Exception):
    """An operand that the decoder has no form for."""


def main():
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    read = lambda name: open(f"{sys.argv[1]}/{name}").read()
    subtarget, records = read("subtarget.inc"), json.loads(read("x86.json"))
    classes = write_instructions(records, infos(read("instrinfo.inc")))
    write_models(subtarget, classes)


def infos(text):
    """Of each instruction: number of operands, of results, class, and flags."""
    found = {}
    for line in re.finditer(r"^ *\{ \d+,\t(\d+),\t(\d+),\t\d+,\t(\d+),.*,\t([^,]*), 0x\w+ULL \},  // Inst #\d+ = (\w+)$", text, re.M):
        found[line[5]] = int(line[1]), int(line[2]), int(line[3]), set(re.findall(r"MCID::(\w+)", line[4]))
    return found


def register_class(name, records):
    record = records[name]
    if "RegisterOperand" in record["!superclasses"]:
        name = record["RegClass"]["def"]
    for pattern, kind in REGISTERS:
        if re.match(pattern, name):
            return kind
    raise Unknown(name)


class Shape:
    """Which operand is where in the encoding: what is left of the registers, in order."""

    def __init__(self, form, has_vvvv, results):
        vvvv = ["vvvv"] if has_vvvv else []
        self.modrm, self.registers = "-", []
        if form in (40, 24):
            self.modrm, self.registers = "rm"[form == 24], ["rm", *vvvv, "reg"]
        elif form in (41, 25):
            self.modrm, self.registers = "rm"[form == 25], ["reg", *vvvv, "rm", "last"]
        elif form in (42, 26):
            self.modrm, self.registers = "rm"[form == 26], ["reg", *(["vvvv", "rm"] if results == 2 else ["rm", "vvvv"])]  # Gathers.
        elif form in (43, 27):
            self.modrm, self.registers = "rm"[form == 27], ["reg", "vvvv", "last", "rm"]
        elif form in (44, 28):
            self.modrm, self.registers = "rm"[form == 28], ["reg", "rm"]
        elif form in (46, 47, 30, 31):
            self.modrm, self.registers = "rm"[form < 40], [*vvvv, "rm"]
        elif 32 <= form < 40 or 48 <= form < 56:
            self.modrm, self.registers = "rm"[form < 40] + str(form % 8), [*vvvv, "rm"]
        elif 56 <= form < 64:
            self.modrm = f"r{form % 8}"
        elif form >= 64:
            self.modrm = f"={form + 128:02x}"
        elif form == 2:
            self.registers = ["opcode"]
        elif form not in (1, 3, 4, 5, 6, 7, 8, 9):
            raise Unknown(f"form {form}")

    def next(self):
        if not self.registers:
            raise Unknown("too many registers")
        return self.registers.pop(0)


def operands(record, records):
    """As mca/src/forms.rs reads them, in LLVM's order, and how many LLVM counts."""
    shape = Shape(number(record["FormBits"]), record["hasVEX_4V"], len(record["OutOperandList"]["args"]))
    immediate = record["ImmT"]["def"]
    tied = dict(re.findall(r"\$(\w+) = \$(\w+)", record["Constraints"]))
    tied |= {b: a for a, b in tied.items()}
    parts, names, count = [], {}, 0
    for (kind, name) in record["OutOperandList"]["args"] + record["InOperandList"]["args"]:
        kind, info = kind["def"], records[kind["def"]]
        if kind == "variable_ops":
            continue
        inner = (info.get("MIOperandInfo") or {}).get("args") or []
        size = info.get("Size") or 0
        bytes_ = str(size // 8) if size else "?"
        slots = max(1, len(inner))
        is_register = any(x in info["!superclasses"] for x in ("RegisterClass", "RegisterOperand"))
        if name in tied and tied[name] in names:
            part = f"={names[tied[name]]}"
        elif is_register or kind == "SEGMENT_REG":
            of = register_class(kind, records)
            part = f"aaa:{of}" if record["hasEVEX_K"] and re.match(r"VK\d+WM", kind) else f"{shape.next()}:{of}"
        elif len(inner) == 5:
            if shape.next() != "rm":
                raise Unknown("memory out of place")
            index = inner[2][0]["def"]
            # With a vector as index it is many places.
            part = f"mem:?/{register_class(index, records)}" if index.startswith("VR") else f"mem:{bytes_}"
        elif kind.startswith("srcidx") or kind.startswith("dstidx"):
            part = ("rsi" if kind.startswith("srcidx") else "rdi") + f":{int(kind[6:]) // 8}"
        elif kind.startswith("offset64_"):
            part = f"abs:{int(kind[9:]) // 8}"
        elif kind.startswith("offset"):
            raise Unknown("short address")
        elif kind == "ccode":
            part = "cond"
        elif kind == "AVX512RC":
            part = "imm:0"
        elif "brtarget" in kind or immediate.endswith("PCRel"):
            part = f"rel:{IMMEDIATES[immediate]}"
        elif immediate == "Imm8Reg":
            raise Unknown("number beside a register in the last byte")
        elif immediate in IMMEDIATES:
            is_second = any(x.startswith("imm:") for x in parts)
            part = "imm:1" if is_second and number(record["FormBits"]) == 7 else f"imm:{IMMEDIATES[immediate]}"
        else:
            raise Unknown(f"{kind} without a number")
        names[name] = len(parts)
        parts.append(part)
        count += slots
    if shape.registers not in ([], ["last"]) and shape.modrm[0] != "=":
        raise Unknown(f"no operand for {shape.registers}")
    return shape.modrm, parts, count


def write_instructions(records, info):
    lines, classes, left_out = [], {}, {}
    for name in sorted(records["!instanceof"]["X86Inst"], key=lambda x: info[x][2] if x in info else 0):
        record = records[name]
        encoding = number(record["OpEncBits"])
        predicates = " ".join(x["def"] for x in record["Predicates"])
        explicit = record["explicitOpPrefix"]["def"]
        hidden = record["isCodeGenOnly"] and not record["ForceDisassemble"] or record["isAsmParserOnly"] or record["isPseudo"]
        is_other = NOT_HERE.search(predicates) or encoding == 2 or number(record["OpMapBits"]) not in MAPS or explicit in ("ExplicitREX2", "ExplicitEVEX")
        if hidden or is_other or record["hasEVEX_NF"] or record["hasEVEX_U"] or number(record["FormBits"]) in (0, 10):
            continue
        try:
            modrm, parts, count = operands(record, records)
        except Unknown as why:
            left_out.setdefault(str(why), []).append(name)
            continue
        slots, defs, of, flags = info[name]
        if slots != count:
            raise SystemExit(f"{name}: {count} operands, and LLVM has {slots}")
        size = number(record["OpSizeBits"])
        scale = number(record["CD8_Scale"])
        attributes = [text for text, holds in {
            "wig": record["IgnoresW"], "w": record["hasREX_W"], "lig": record["ignoresVEX_L"], "256": record["hasVEX_L"],
            "512": record["hasEVEX_L2"], "o16": size == 1, "o32": size == 2, "k": record["hasEVEX_K"], "z": record["hasEVEX_Z"],
            "b": record["hasEVEX_B"], "rc": record["hasEVEX_RC"], "lock": record["hasLockPrefix"], "rep": record["hasREPPrefix"],
            "a32": number(record["AdSizeBits"]) == 2,
            f"disp{scale}": scale > 1}.items() if holds]
        registers = lambda key: ",".join(x["def"] for x in record[key] if x["def"] not in SKIPPED_REGISTERS) or "-"
        what = "".join(letter for flag, letter in (("MayLoad", "l"), ("MayStore", "s"), ("Call", "c"), ("Return", "r"), ("Branch", "j")) if flag in flags)
        lines.append(" ".join([
            name, mnemonic(record["AsmString"]), ("legacy", "vex", "", "evex")[encoding], MAPS[number(record["OpMapBits"])],
            f"{number(record['Opcode']):02x}", PREFIXES[number(record["OpPrefixBits"])], modrm, ",".join(attributes) or "-",
            str(defs), ",".join(parts) or "-", registers("Defs"), registers("Uses"), what or "-", str(of)]))
        classes[name] = of
    with open(f"{DATA}/instructions.txt", "w") as f:
        f.write(HEAD + "# Name, mnemonic, encoding, map, opcode, prefix, modrm, attributes, results, operands, writes, reads, flags, class: see src/forms.rs.\n")
        f.write("\n".join(lines) + "\n")
    print(f"{len(lines)} instructions; not decoded: " + ", ".join(f"{len(names)} ({why}: {names[0]})" for why, names in left_out.items()))
    return classes


def mnemonic(text):
    text = re.sub(r"\$\{?cond\}?", "", text.split("\t")[0])
    return re.sub(r"\{([^|{}]*)(?:\|([^{}]*))?\}", lambda m: m[2] or "", text).strip().replace(" ", "_") or "-"


def table(text, name, fields):
    """The rows of a table in C++, as lists of texts."""
    start = text.index(f" {name}[] = {{")
    body = text[start:text.index("\n};", start)]
    return [[x.strip() for x in row.split(",")][:fields] for row in re.findall(r"^ *\{ *(.*?) *\},? *(?://.*)?$", body, re.M)]


def write_models(text, classes):
    writes, latencies, advances = table(text, "X86WriteProcResTable", 3), table(text, "X86WriteLatencyTable", 2), table(text, "X86ReadAdvanceTable", 3)
    models = {}
    for model in CPUS.values():
        start = text.index(f"MCSchedModel {model}Model = {{")
        models[model] = [x.split(",")[0].split("//")[0].strip() for x in text[start:text.index("};", start)].splitlines()[1:]]
    variants, idioms = variants_of(text, {x[9] for x in models.values()}), idioms_of(text)
    for cpu, model in CPUS.items():
        numbers = models[model]
        processor = numbers[9]
        resources = table(text, f"{model}ModelProcResources", 5)
        extra, files = extra_of(text, model)
        optional = lambda n: resources[n][3] if n else "-"
        lines = [f"cpu {numbers[0]} {extra[0] or numbers[1]} {extra[1] or '-'} {optional(extra[2])} {optional(extra[3])}"]
        start = text.find(f"{model}ModelProcResourceSubUnits[] = {{")
        members = [int(x) for x in re.findall(r"(\d+),", re.sub("//.*", "", text[start:text.index("};", start)]))]
        for name, units, parent, buffer, first in resources[1:]:
            first = int(first.rpartition("+")[2]) if "+" in first else None
            inner = members[first:first + int(units)] if first is not None else []
            name = name.strip('"')
            lines.append(f"resource {name} {units} {buffer if int(buffer) >= 0 else '-'} {int(parent) - 1 if int(parent) else '-'} " + (",".join(str(x - 1) for x in inner) or "-"))
        lines += files
        rows = table(text, f"{model}ModelSchedClasses", 11)
        same, seen, waiting = {}, set(), sorted(set(classes.values()))
        while waiting:
            of = waiting.pop()
            if of in seen:
                continue
            seen.add(of)
            uops, begin, end, _, res, res_count, lat, lat_count, adv, adv_count = rows[of][0].rpartition(" ")[2:] + tuple(rows[of][1:10])
            if uops == "8191":
                continue
            if uops == "8190":
                choices = variants.get((of, processor))
                if choices:
                    lines.append(f"depends {of} " + " ".join(f"{when}?{to}" for when, to in choices))
                    waiting += [to for _, to in choices]
                continue
            pick = lambda rows, first, count: rows[int(first):int(first) + int(count)]
            write = lambda x: "-" if x == "0" else x
            if any(int(x[0]) < 0 for x in pick(latencies, lat, lat_count)):
                raise SystemExit(f"{cpu}, class {of}: unknown latency")
            costs = " ".join([uops, ("b" if begin == "true" else "") + ("e" if end == "true" else "") or "-",
                              ",".join(f"{int(x[0]) - 1}*{x[1]}" for x in pick(writes, res, res_count)) or "-",
                              ",".join(f"{x[0]}@{write(x[1])}" for x in pick(latencies, lat, lat_count)) or "-",
                              ",".join(f"{x[0]}:{write(x[1])}:{x[2]}" for x in pick(advances, adv, adv_count)) or "-"])
            same.setdefault(costs, []).append(of)
        lines += [f"costs {','.join(map(str, sorted(some)))} {costs}" for costs, some in same.items()]
        lines += [f"named {name} {classes[name]}" for name in NAMED]
        lines += [f"idiom {kind} {when} {which} " + " ".join(names) for kind, processors, when, which, names in idioms if processor in processors]
        with open(f"{DATA}/{cpu}.txt", "w") as f:
            f.write(HEAD + "# What each kind of line has: see src/tables.rs.\n" + "\n".join(lines) + "\n")
        print(f"{cpu}: {len(seen)} classes, {len(same)} different ones")


def extra_of(text, model):
    """Reorder buffer, retired per cycle, resources of the load and store queues; and lines for the register files."""
    start = text.find(f"MCExtraProcessorInfo {model}ModelExtraInfo = {{")
    if start < 0:
        return (None, None, 0, 0), []
    values = [x.split("//")[0].strip(" ,") for x in text[start:text.index("};", start)].splitlines()[1:]]
    costs = table(text, f"{model}ModelRegisterCosts", 3)
    lines = []
    for _, size, count, first, moves, zeros in table(text, f"{model}ModelRegisterFiles", 6)[1:]:
        some = costs[int(first):int(first) + int(count)]
        named = " ".join(f"{re.sub('X86::|RegClassID', '', name)}:{cost}:{move}" for name, cost, move in some)
        lines.append(f"file {size} {moves if moves != '0' else '-'} {zeros} {named}")
    return (values[0], None if values[1] == "0" else values[1], int(values[6]), int(values[7])), lines


TOKEN = re.compile(r"\s*(?:(MI(?:->|\.)getOperand\((\d+)\)\.get(Reg|Imm)\(\))|(MI(?:->|\.)getOperand\((\d+)\)\.isImm\(\))|(X86_MC::\w+\(\*?MI\))"
                   r"|(MI->getOpcode\(\))|X86::(\w+)|(-?\d+)|(true)|(&&|\|\||==|!=|[()!]))")


def condition(text):
    """An expression of C++ as src/tables.rs reads it."""
    tokens, at = [], 0
    text = text.strip()
    while at < len(text):
        match = TOKEN.match(text, at)
        if not match:
            raise SystemExit(f"a condition that is not known: {text[at:]}")
        tokens.append(match)
        at = match.end()

    def sign():
        return tokens[0][11] if tokens else None

    def either():
        parts = [both()]
        while sign() == "||":
            tokens.pop(0)
            parts.append(both())
        return parts[0] if len(parts) == 1 else f"any({','.join(parts)})"

    def both():
        parts = [one()]
        while sign() == "&&":
            tokens.pop(0)
            parts.append(one())
        parts = [x for x in parts if x != "always"] or ["always"]
        return parts[0] if len(parts) == 1 else f"all({','.join(parts)})"

    def one():
        token = tokens.pop(0)
        if token[11] == "(":
            inner = either()
            tokens.pop(0)
            return inner
        if token[11] == "!":
            return f"not({one()})"
        if token[4] or token[10]:
            return "always"  # A number where we have none but numbers.
        if token[6]:
            if "isThreeOperandsLEA" in token[6]:
                return "all(not(noreg(1)),not(noreg(3)),not(is(4,0)))"
            raise SystemExit(f"a condition that is not known: {token[6]}")
        compare, other = tokens.pop(0)[11], tokens.pop(0)
        operand = token[2]
        if token[3] == "Reg":
            found = f"same({operand},{other[2]})" if other[2] else f"named({operand},{other[8]})"
        else:
            value = CONDITIONS.index(other[8].removeprefix("COND_")) if other[8] else other[9]
            found = f"is({operand},{value})"
        return f"not({found})" if compare == "!=" else found

    return either()


def variants_of(text, processors):
    """By class and processor: conditions and the classes that they lead to."""
    start = text.index("unsigned resolveVariantSchedClassImpl(")
    body = text[start:text.index("\n}\n", start)]
    found = {}
    for case in re.split(r"\n  case ", body)[1:]:
        of = int(case.split(":")[0])
        for part in re.split(r"\n    if \(CPUID == ", case)[1:]:
            processor = part.split(")")[0]
            if processor not in processors:  # They have conditions that ours have not.
                continue
            choices = []
            for choice in re.finditer(r"\n      (?:if \((.*?)\)\n\s*)?return (\d+);", part, re.S):
                choices.append((condition(choice[1]) if choice[1] else "always", int(choice[2])))
            found[of, processor] = choices
    return found


def idioms_of(text):
    found = []
    text = text[text.index("#ifdef GET_STIPREDICATE_DEFS_FOR_MC_ANALYSIS"):]
    for kind, function in (("zero", "isZeroIdiom"), ("breaking", "isDependencyBreaking"), ("move", "isOptimizableRegisterMove")):
        start = text.index(f"::{function}(")
        body = text[start:text.index("\n}", start)]
        names = []
        for part in re.finditer(r"  case X86::(\w+):|    if \((ProcessorID.*?)\) \{\n(.*?)\n    \}|    break;", body, re.S):
            if part[1]:
                names.append(part[1])
            elif part[2]:
                which = ",".join(re.findall(r"Mask\.setBit\((\d+)\)", part[3])) or "-"
                when = re.search(r"return (.*);", part[3], re.S)[1]
                found.append((kind, set(re.findall(r"== (\d+)", part[2])), condition(when), which, names))
            else:
                names = []
    return found


if __name__ == "__main__":
    main()
