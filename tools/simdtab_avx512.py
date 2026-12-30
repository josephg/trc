#!/usr/bin/env python3
"""Makes core/src/avx512.txt: what LLVM's names for AVX-512 that core_arch declares are in instructions of x86-64, and
the `simd_*` intrinsics with vectors of 64 bytes.

    tools/simdtab_avx512.py > core/src/avx512.txt

Needs clang and the sources of the standard library. The lines are as those of tools/simdtab_x86.py, which says what
their parts mean. What operands a name has comes from its declaration in core_arch; `INSTRUCTIONS` has the instruction
of each family of names, and in which order it wants the operands.
A constant that says how to round has a line for each value: 4 (as the processor is set) and 8 to 11, or 8 and 12 where
it only says that there are no exceptions. `:`, `;` and `<` stand for 10 to 12, as the characters behind `9`.
"""
import collections
import glob
import re
import subprocess
import sys
import tempfile

import rustversion  # rustc of the version that we follow

ROUNDING = {"4": "", "8": "{rn-sae}", "9": "{rd-sae}", ":": "{ru-sae}", ";": "{rz-sae}"}
NO_EXCEPTIONS = {"4": "", "8": "{sae}", "<": "{sae}"}
SCALES = "1248"
NUMBERS = ["ax", "r11", "cx"]
MASKS = {"8": "w", "16": "w", "32": "d", "64": "q"}

Param = collections.namedtuple("Param", "name type")


def declarations():
    """The names, each with its parameters and the type of the result."""
    root = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    arch = f"{root}/lib/rustlib/src/rust/library/stdarch/crates/core_arch/src"
    declared = re.compile(
        r'link_name = "llvm\.(x86\.avx512[^"]*)"\s*\)?\]\s*(?:#\[[^\]]*\]\s*)*(?:pub )?(?:unsafe |safe )?'
        r"fn \w+\(([^)]*)\)(?:\s*->\s*([^;]+))?;"
    )
    found = {}
    for path in sorted(glob.glob(f"{arch}/x86/*.rs") + glob.glob(f"{arch}/x86_64/*.rs")):
        with open(path) as f:
            text = f.read()
        for m in declared.finditer(text):
            params = [Param(*(x.strip() for x in p.split(":"))) for p in m[2].split(",") if p.strip()]
            found.setdefault(m[1], (params, (m[3] or "-").strip()))
    return found


def bits(type):
    """The size of a vector, or None for a number."""
    if m := re.fullmatch(r"[iuf](\d+)x(\d+)", type):
        return int(m[1]) * int(m[2])
    if m := re.fullmatch(r"__m(128|256|512)(?:[idh]|bh)?", type):
        return int(m[1])
    return {"f16": 128, "f32": 128, "f64": 128}.get(type)


def register(size, n):
    return {128: "xmm", 256: "ymm", 512: "zmm"}[max(size, 128)] + str(n)


def general(n, size):
    """General register `n` of those that numbers are in."""
    name = NUMBERS[n]
    if name == "r11":
        return "r11" if size == 64 else "r11d"
    return ("r" if size == 64 else "e") + name


class Operands:
    """Where the operands of a name are. `v`: the vectors, `x`: the numbers in registers, `mask`: the one that says
    which lanes count."""

    def __init__(self, short, params, result):
        self.v, self.x, self.kinds, self.sizes = [], [], [], []
        self.immediate = self.control = self.mask = None
        for name, type in params:
            # There it is an immediate as any other: any of its values may be asked for.
            if name == "rounding" and "vcvtps2ph" in short:
                name = "imm8"
            if (size := bits(type)) is not None:
                self.v.append(register(size, len(self.v)))
                self.sizes.append(size)
                self.kinds.append("v")
            elif name in ("rounding", "sae", "scale"):
                self.control = name
                self.kinds.append(None)
            elif name in ("imm5", "imm8", "op", "mantissas"):
                self.immediate = "II"
                self.kinds.append("i")
            else:
                width = re.search(r"\d+", type)[0] if not type.startswith("*") else "64"
                if name in ("mask", "k", "m"):
                    self.mask = f"kmov{MASKS[width]} k1, {general(len(self.x), 64 if width == '64' else 32)}"
                self.x.append(general(len(self.x), 64 if width == "64" else 32))
                self.kinds.append("x")
        self.result = bits(result)
        self.gives = "v" if self.result else {"-": "-"}.get(result, "t" if result.startswith("(") else "x")
        self.result_type = result

    def wide(self):
        return max(self.sizes + [self.result or 0]) > 128


def fill_in(op, order, o, control):
    """One instruction. `order` names its operands: a, b, c, d the vectors, r the result, i the constant, x, y numbers in
    registers; `*`: this one is what the mask leaves, and is the result; `z`: what the mask leaves out is zero."""
    parts, result = [], None
    if control:
        # It stands behind the registers, but before an immediate.
        at = order.split().index("i") if order.endswith(" i") else len(order.split())
    for what in order.split():
        name, flags = what[0], what[1:]
        if name == "r":
            text = register(o.result, 0) if o.gives == "v" else "k0"
            result = text
        elif name in "abcd":
            text = o.v["abcd".index(name)]
        elif name in "xy":
            text = o.x["xy".index(name)]
        elif name == "i":
            text = o.immediate
        if "=" in flags:
            result = text
        if "*" in flags:
            result = text
            text += " {k1}" + (" {z}" if "z" in flags else "")
        parts.append(text)
    if control:
        parts.insert(at, control)
    asm = f"{op} " + ", ".join(parts)
    before = f"{o.mask}; " if "{k1}" in asm else ""
    after = ""
    if result == "k0":
        width = re.search(r"\d+", o.result_type)[0]
        after = f"; kmov{MASKS[width]} {general(0, 64 if width == '64' else 32)}, k0"
    elif o.gives == "v" and result != register(o.result, 0):
        wide = max(o.result, 128)
        after = f"; vmovaps {register(wide, 0)}, {register(wide, int(re.search(r'[0-9]+$', result)[0]))}"
    return before + asm + after


# Names without `x86.avx512.` and the size at the end, then the instruction, in which `\\1` is as in `re`, and the
# order of its operands, see `fill_in`.
INSTRUCTIONS = [
    # Two vectors, one result.
    (r"(add|sub|mul|div)\.(ps|pd|ph)", r"v\1\2", "r a b"),
    (r"(min|max)\.(ps|pd|ph)", r"v\1\2", "r a b"),
    (r"sqrt\.(ps|pd|ph)", r"vsqrt\1", "r a"),
    (r"(packssdw|packsswb|packusdw|packuswb)", r"v\1", "r a b"),
    (r"(pavg|pmulh|pmulhu|psll|psra|psrl)\.([bwdq])", r"v\1\2", "r a b"),
    (r"(psllv|psrav|psrlv)\.([wdq])", r"v\1\2", "r a b"),
    (r"pmaddubs\.w", "vpmaddubsw", "r a b"),
    (r"pmaddw\.d", "vpmaddwd", "r a b"),
    (r"pmul\.hr\.sw", "vpmulhrsw", "r a b"),
    (r"pmultishift\.qb", "vpmultishiftqb", "r a b"),
    (r"psad\.bw", "vpsadbw", "r a b"),
    (r"pshuf\.b", "vpshufb", "r a b"),
    (r"vpermilvar\.(ps|pd)", r"vpermil\1", "r a b"),
    (r"dbpsadbw", "vdbpsadbw", "r a b i"),
    (r"conflict\.([dq])", r"vpconflict\1", "r a"),
    # The numbers of the lanes come first in the instruction.
    (r"permvar\.df", "vpermpd", "r b a"),
    (r"permvar\.di", "vpermq", "r b a"),
    (r"permvar\.hi", "vpermw", "r b a"),
    (r"permvar\.qi", "vpermb", "r b a"),
    (r"permvar\.sf", "vpermps", "r b a"),
    (r"permvar\.si", "vpermd", "r b a"),
    (r"vpermi2var\.(d|q|ps|pd)", r"vpermi2\1", "b= a c"),
    (r"vpermi2var\.hi", "vpermi2w", "b= a c"),
    (r"vpermi2var\.qi", "vpermi2b", "b= a c"),
    # The first one is added to.
    (r"(vpdpbusds?|vpdpwssds?)", r"\1", "a= b c"),
    (r"vpmadd52([hl])\.uq", r"vpmadd52\1uq", "a= b c"),
    (r"pternlog\.([dq])", r"vpternlog\1", "a= b c i"),
    (r"(vfmadd|vfmaddsub)\.(ps|pd|ph)", r"\g<1>213\2", "a= b c"),
    (r"vfmadd\.f16", "vfmadd213sh", "a= b c"),
    (r"vfmadd\.f32", "vfmadd213ss", "a= b c"),
    (r"vfmadd\.f64", "vfmadd213sd", "a= b c"),
    # Masks as the result.
    (r"fpclass\.(ps|pd|ph)", r"vfpclass\1", "r a i"),
    (r"mask\.fpclass\.(ss|sd|sh)", r"vfpclass\1", "r* a i"),
    (r"mask\.cmp\.(ps|pd|ph|ss|sd|sh)", r"vcmp\1", "r* a b i"),
    (r"vcomi\.(ss|sd|sh)", r"vcmp\1", "r a b i"),
    (r"vpshufbitqmb", "vpshufbitqmb", "r a b"),
    # Lanes brought together, or apart.
    (r"mask\.(compress|expand)\.(ps|pd)", r"v\1\2", "b* a"),
    (r"mask\.(compress|expand)\.([bwdq])", r"vp\1\2", "b* a"),
    (r"mask\.compress\.store\.(ps|pd)", r"vcompress\1", "m* a"),
    (r"mask\.compress\.store\.([bwdq])", r"vpcompress\1", "m* a"),
    (r"mask\.expand\.load\.(ps|pd)", r"vexpand\1", "a* m"),
    (r"mask\.expand\.load\.([bwdq])", r"vpexpand\1", "a* m"),
    (r"mask\.pmov(s|us|)\.([a-z]{2})", r"vpmov\1\2", "b* a"),
    (r"mask\.pmov(s|us|)\.([a-z]{2})\.mem", r"vpmov\1\2", "m* a"),
    # One vector.
    (r"mask\.(cvtpd2dq|cvtpd2ps|cvtpd2qq|cvtpd2udq|cvtpd2uqq|cvtps2dq|cvtps2qq|cvtps2udq|cvtps2uqq|cvtqq2ps|cvtuqq2ps)", r"v\1", "b* a"),
    (r"mask\.(cvtps2pd|cvttp[ds]2u?(?:dq|qq))", r"v\1", "b* a"),
    (r"mask\.vcvtph2ps", "vcvtph2ps", "b* a"),
    (r"mask\.vcvtps2ph", "vcvtps2ph", "b* a i"),
    (r"(rcp14|rsqrt14)\.(ps|pd)", r"v\1\2", "b* a"),
    (r"mask\.getexp\.(ps|pd|ph)", r"vgetexp\1", "b* a"),
    (r"mask\.(getmant|reduce|rndscale)\.(ps|pd|ph)", r"v\1\2", "b* a i"),
    # Two vectors and what the mask leaves.
    (r"mask\.scalef\.(ps|pd|ph|ss|sd|sh)", r"vscalef\1", "c* a b"),
    (r"mask\.range\.(ps|pd|ss|sd)", r"vrange\1", "c* a b i"),
    (r"mask\.(add|sub|mul|div)\.(ss|sd|sh)\.round", r"v\1\2", "c* a b"),
    (r"mask\.(min|max)\.(ss|sd|sh)\.round", r"v\1\2", "c* a b"),
    (r"mask\.sqrt\.(ss|sd|sh)", r"vsqrt\1", "c* a b"),
    (r"mask\.cvtsd2ss\.round", "vcvtsd2ss", "c* a b"),
    (r"mask\.cvtss2sd\.round", "vcvtss2sd", "c* a b"),
    (r"mask\.getexp\.(ss|sd|sh)", r"vgetexp\1", "c* a b"),
    (r"mask\.(getmant|reduce|rndscale)\.(ss|sd|sh)", r"v\1\2", "c* a b i"),
    (r"(rcp14|rsqrt14)\.(ss|sd)", r"v\1\2", "c* a b"),
    (r"mask\.fixupimm\.(ps|pd|ss|sd)", r"vfixupimm\1", "a* b c i"),
    (r"maskz\.fixupimm\.(ps|pd|ss|sd)", r"vfixupimm\1", "a*z b c i"),
    # Only of f16.
    (r"mask\.(rcp|rsqrt)\.ph", r"v\1ph", "b* a"),
    (r"mask\.(rcp|rsqrt)\.sh", r"v\1sh", "c* a b"),
    (r"mask\.(vcvt(?:t?ph2(?:u?dq|u?qq|u?w|pd|psx)|(?:u?dq|u?qq|pd)2ph|ps2phx))", r"\1", "b* a"),
    (r"mask\.(vcvt(?:s[sd]2sh|sh2s[sd]))\.round", r"\1", "c* a b"),
    # Of two lanes each is one number.
    (r"mask\.(vfc?(?:mul|madd))\.(cph|csh)", r"\1\2", "c* a b"),
    (r"maskz\.(vfc?madd)\.(cph|csh)", r"\1\2", "c*z a b"),
    # bf16
    (r"cvtne2ps2bf16", "vcvtne2ps2bf16", "r a b"),
    (r"cvtneps2bf16", "vcvtneps2bf16", "r a"),
    (r"mask\.cvtneps2bf16", "vcvtneps2bf16", "b* a"),
    (r"dpbf16ps", "vdpbf16ps", "a= b c"),
]


INTEGER = {"16": "w", "32": "dq", "64": "qq"}
FLOAT = {"16": "ph", "32": "ps", "64": "pd"}


def conversions(name, o, control):
    """Between a number in a register and the first lane."""
    if m := re.fullmatch(r"v?cvt(t?)(s[sdh])2(u?)si(32|64|)", name):
        op = f"vcvt{m[1]}{m[2]}2{m[3]}si"
        return f"{op} {'rax' if m[4] == '64' else 'eax'}, xmm0{', ' + control if control else ''}"
    if m := re.fullmatch(r"v?cvt(u?)si(64|)2(s[sdh])(32|64|)", name):
        number = o.x[0]
        return f"vcvt{m[1]}si2{m[3]} xmm0, xmm0, {control + ', ' if control else ''}{number}"
    if m := re.fullmatch(r"([us])itofp\.round\.v\d+f(\d+)\.v\d+i(\d+)", name):
        op = f"vcvt{'u' if m[1] == 'u' else ''}{INTEGER[m[3]]}2{FLOAT[m[2]]}"
        return f"{op} {register(o.result, 0)}, {o.v[0]}{', ' + control if control else ''}"
    return None


def gathers(name, params, o, scale):
    """Lanes from, or to, places of which each has its own distance."""
    if not (m := re.match(r"(gather|scatter)", name)):
        return None
    kind = {p.name: p.type for p in params}
    index = "d" if kind["offsets"].startswith("i32") else "q"
    lane, size = re.match(r"([if])(\d+)", kind["src"]).groups()
    what = ("p" if lane == "i" else "") + m[1] + index
    what += {"i32": "d", "i64": "q", "f32": "ps", "f64": "pd"}[lane + size]
    count = min(bits(kind["src"]) // int(size), bits(kind["offsets"]) // (32 if index == "d" else 64))
    # The registers that hold as many lanes as are moved.
    offsets = register(count * (32 if index == "d" else 64), 1 if m[1] == "gather" else 0)
    lanes = register(count * int(size), 0 if m[1] == "gather" else 1)
    place = f"[rax + {offsets}*{scale}] {{k1}}"
    if m[1] == "gather":
        return f"{o.mask}; v{what} {lanes} {{k1}}, [rax + {offsets}*{scale}]"
    return f"{o.mask}; v{what} {place}, {lanes}"


def instructions(name, params, result, control_value):
    """What `name` is, for one value of the constant that says how to round, or None."""
    o = Operands(name, params, result)
    short = re.sub(r"^x86\.avx512(fp16|bf16|)\.", "", name)
    if asm := gathers(short, params, o, control_value):
        return asm
    if m := re.fullmatch(r"vp2intersect\.([dq])\.\d+", short):
        return f"vp2intersect{m[1]} k0, {o.v[0]}, {o.v[1]}; kmovw eax, k0; kmovw r11d, k1"
    control = rounds(name).get(control_value, "")
    if asm := conversions(short, o, control):
        return asm
    short = re.sub(r"\.(128|256|512)$", "", short)
    for pattern, op, order in INSTRUCTIONS:
        if not (m := re.fullmatch(pattern, short)):
            continue
        if "m*" in order or " m" in order:
            order_, place = order.replace("m*", "x*").replace(" m", " x"), True
        else:
            order_, place = order, False
        asm = fill_in(m.expand(op), order_, o, control)
        if place:
            asm = re.sub(r"(vp?(?:compress|expand|mov)\S* (?:.*, )?)rax", r"\1[rax]", asm)
        return asm
    return None


INTEGERS = [(kind, size) for kind in "iu" for size in (8, 16, 32, 64)]
FLOATS = [("f", 32), ("f", 64)]
LETTER = {8: "b", 16: "w", 32: "d", 64: "q"}
PACKED = {32: "ps", 64: "pd"}
SIGNED = {"i": "s", "u": "u"}
# Those that a `simd_*` needs, as in `sse::enough`: AVX512F, with AVX512BW, with AVX512FP16.
F, BW, FP16 = 7, 8, 9


def of_64_bytes():
    """The `simd_*` intrinsics with vectors of 64 bytes: name, operands and result, types, level, instructions."""

    def type_of(kind, size, bytes=64):
        return f".v{bytes * 8 // size}{kind}{size}"

    def mask_to_lanes(size):
        # All ones in the lanes of k1.
        if size < 32:
            return f"vpmovm2{LETTER[size]} zmm0, k1"
        return f"vpternlog{LETTER[size]} zmm0 {{k1}} {{z}}, zmm0, zmm0, 0xff"

    def lanes_to_mask(size):
        return f"vptestm{LETTER[size]} k1, zmm0, zmm0"

    for kind, size in INTEGERS:
        t, letter, level = type_of(kind, size), LETTER[size], F if size > 16 else BW
        for op in ("add", "sub"):
            yield f"simd_{op}", "vv>v", t, level, f"vp{op}{letter} zmm0, zmm0, zmm1"
            if size < 32:
                sign = "" if kind == "i" else "u"
                yield f"simd_saturating_{op}", "vv>v", t, level, f"vp{op}{sign}s{letter} zmm0, zmm0, zmm1"
        if size in (16, 32):
            yield "simd_mul", "vv>v", t, level, f"vpmull{letter} zmm0, zmm0, zmm1"
        for op in ("and", "or", "xor"):
            yield f"simd_{op}", "vv>v", t, F, f"vp{op}d zmm0, zmm0, zmm1"
        for op, shift in (("shl", "vpsll"), ("shr", "vpsra" if kind == "i" else "vpsrl")):
            if size > 8:
                yield f"simd_{op}", "vk>v", t, level, f"{shift}{letter} zmm0, zmm0, II"
                yield f"simd_{op}", "vu>v", t, level, f"{shift}{letter} zmm0, zmm0, xmm1"
                yield f"simd_{op}", "vv>v", t, level, f"{shift}v{letter} zmm0, zmm0, zmm1"
        for number, op in enumerate(("eq", "lt", "le", None, "ne", "ge", "gt")):
            if op:
                compare = f"vpcmp{'u' if kind == 'u' else ''}{letter} k1, zmm0, zmm1, {number}"
                yield f"simd_{op}", "vv>v", t, level, f"{compare}; {mask_to_lanes(size)}"
        for op in ("min", "max"):
            for name in (op, "i" + op):
                yield f"simd_{name}", "vv>v", t, level, f"vp{op}{SIGNED[kind]}{letter} zmm0, zmm0, zmm1"
        yield "simd_neg", "v>v", t, level, f"vpxord zmm1, zmm1, zmm1; vpsub{letter} zmm0, zmm1, zmm0"
        if kind == "i":
            yield "simd_abs", "v>v", t, level, f"vpabs{letter} zmm0, zmm0"
        number = "rax" if size == 64 else "eax"
        yield "simd_splat", "x>v", t, level, f"vpbroadcast{letter} zmm0, {number}"
        lanes = 512 // size
        move = "w" if lanes < 32 else "d" if lanes == 32 else "q"
        result = "rax" if move == "q" else "eax"
        yield "simd_bitmask", "v>x", t, level, f"{lanes_to_mask(size)}; kmov{move} {result}, k1"
        to_mask = f"kmov{move} k1, {result}"
        yield "simd_select_bitmask", "xvv>v", t, level, f"{to_mask}; vpblendm{letter} zmm0 {{k1}}, zmm1, zmm0"
        if kind == "i":
            moved = f"vmovdqu{size}"
            load = f"{lanes_to_mask(size)}; {moved} zmm1 {{k1}}, [rax]; vmovaps zmm0, zmm1"
            yield "simd_masked_load", "vxv>v", t, level, load
            yield "simd_masked_store", "vxv>-", t, level, f"{lanes_to_mask(size)}; {moved} [rax] {{k1}}, zmm1"
    for kind, size in FLOATS:
        t, end = type_of(kind, size), PACKED[size]
        letter = LETTER[size]
        for op in ("add", "sub", "mul", "div"):
            yield f"simd_{op}", "vv>v", t, F, f"v{op}{end} zmm0, zmm0, zmm1"
        # As the operators do it: no NaN is less, equal or greater, and all are unequal.
        for op, number in dict(eq=0, lt=1, le=2, ne=4, ge=13, gt=14).items():
            yield f"simd_{op}", "vv>v", t, F, f"vcmp{end} k1, zmm0, zmm1, {number}; {mask_to_lanes(size)}"
        ones = "vpternlogd zmm1, zmm1, zmm1, 0xff"
        yield "simd_neg", "v>v", t, F, f"{ones}; vpsll{letter} zmm1, zmm1, {size - 1}; vpxord zmm0, zmm0, zmm1"
        yield "simd_fabs", "v>v", t, F, f"{ones}; vpsrl{letter} zmm1, zmm1, 1; vpandd zmm0, zmm0, zmm1"
        yield "simd_fsqrt", "v>v", t, F, f"vsqrt{end} zmm0, zmm0"
        for op, number in dict(floor=9, ceil=10, trunc=11, round_ties_even=8).items():
            yield f"simd_{op}", "v>v", t, F, f"vrndscale{end} zmm0, zmm0, {number}"
        for op in ("fma", "relaxed_fma"):
            yield f"simd_{op}", "vvv>v", t, F, f"vfmadd213{end} zmm0, zmm1, zmm2"
        yield "simd_splat", "v>v", t, F, f"vbroadcast{'ss' if size == 32 else 'sd'} zmm0, xmm0"
        lanes = "kmovw k1, eax"
        yield "simd_select_bitmask", "xvv>v", t, F, f"{lanes}; vblendm{end} zmm0 {{k1}}, zmm1, zmm0"
    for kind, size in INTEGERS + FLOATS:
        # Bit by bit: the second where the first is set, else the third.
        yield "simd_select", "vvv>v", type_of(kind, size), F, "vpternlogd zmm0, zmm1, zmm2, 0xca"
    for name in ("simd_cast", "simd_as"):
        yield from casts(name)


def of_f16():
    """The same for vectors of `f16`, of any length."""
    for bytes in (8, 16, 32, 64):
        t, r = f".v{bytes // 2}h16", {32: "ymm", 64: "zmm"}.get(bytes, "xmm")
        as_lanes = f"vpmovm2w {r}0, k1"
        for op in ("add", "sub", "mul", "div"):
            yield f"simd_{op}", "vv>v", t, FP16, f"v{op}ph {r}0, {r}0, {r}1"
        for op, number in dict(eq=0, lt=1, le=2, ne=4, ge=13, gt=14).items():
            yield f"simd_{op}", "vv>v", t, FP16, f"vcmpph k1, {r}0, {r}1, {number}; {as_lanes}"
        ones = f"vpternlogd {r}1, {r}1, {r}1, 0xff"
        yield "simd_neg", "v>v", t, FP16, f"{ones}; vpsllw {r}1, {r}1, 15; vpxord {r}0, {r}0, {r}1"
        yield "simd_fabs", "v>v", t, FP16, f"{ones}; vpsrlw {r}1, {r}1, 1; vpandd {r}0, {r}0, {r}1"
        yield "simd_fsqrt", "v>v", t, FP16, f"vsqrtph {r}0, {r}0"
        for op, number in dict(floor=9, ceil=10, trunc=11, round_ties_even=8).items():
            yield f"simd_{op}", "v>v", t, FP16, f"vrndscaleph {r}0, {r}0, {number}"
        for op in ("fma", "relaxed_fma"):
            yield f"simd_{op}", "vvv>v", t, FP16, f"vfmadd213ph {r}0, {r}1, {r}2"
        yield "simd_splat", "v>v", t, FP16, f"vpbroadcastw {r}0, xmm0"
        yield "simd_select", "vvv>v", t, FP16, f"vpternlogd {r}0, {r}1, {r}2, 0xca"
        move, number = ("q", "rax") if bytes == 128 else ("d", "eax")
        yield "simd_select_bitmask", "xvv>v", t, FP16, f"kmov{move} k1, {number}; vpblendmw {r}0 {{k1}}, {r}1, {r}0"


def casts(name):
    """The types are those of the result and of the operand; the longer of the two has 64 bytes."""
    register = {64: "zmm0", 32: "ymm0", 16: "xmm0", 8: "xmm0"}
    for to, to_size in INTEGERS:
        for kind, size in INTEGERS:
            lanes = 512 // max(size, to_size)
            types = f".v{lanes}{to}{to_size}.v{lanes}{kind}{size}"
            target, source = register[lanes * to_size // 8], register[lanes * size // 8]
            level = BW if {size, to_size} == {8, 16} else F
            if size == to_size:
                yield name, "v>v", types, F, "vmovaps zmm0, zmm0"
            elif size < to_size:
                extend = "vpmovsx" if kind == "i" else "vpmovzx"
                yield name, "v>v", types, level, f"{extend}{LETTER[size]}{LETTER[to_size]} {target}, {source}"
            else:
                yield name, "v>v", types, level, f"vpmov{LETTER[size]}{LETTER[to_size]} {target}, {source}"
    yield name, "v>v", ".v16f32.v16i32", F, "vcvtdq2ps zmm0, zmm0"
    yield name, "v>v", ".v16f32.v16u32", F, "vcvtudq2ps zmm0, zmm0"
    yield name, "v>v", ".v8f64.v8i32", F, "vcvtdq2pd zmm0, ymm0"
    yield name, "v>v", ".v8f64.v8u32", F, "vcvtudq2pd zmm0, ymm0"
    yield name, "v>v", ".v8f64.v8f32", F, "vcvtps2pd zmm0, ymm0"
    yield name, "v>v", ".v8f32.v8f64", F, "vcvtpd2ps ymm0, zmm0"
    # `simd_as` says what comes of numbers that do not fit, these do not.
    for lanes in (4, 8, 16, 32):
        short, long, longest = (register.get(lanes * bytes, "") for bytes in (2, 4, 8))
        h = f".v{lanes}h16"
        yield name, "v>v", f"{h}.v{lanes}i16", FP16, f"vcvtw2ph {short}, {short}"
        yield name, "v>v", f"{h}.v{lanes}u16", FP16, f"vcvtuw2ph {short}, {short}"
        if long:
            yield name, "v>v", f"{h}.v{lanes}f32", FP16, f"vcvtps2phx {short}, {long}"
            yield name, "v>v", f".v{lanes}f32{h}", FP16, f"vcvtph2psx {long}, {short}"
            yield name, "v>v", f"{h}.v{lanes}i32", FP16, f"vcvtdq2ph {short}, {long}"
            yield name, "v>v", f"{h}.v{lanes}u32", FP16, f"vcvtudq2ph {short}, {long}"
        if longest:
            yield name, "v>v", f"{h}.v{lanes}f64", FP16, f"vcvtpd2ph {short}, {longest}"
            yield name, "v>v", f".v{lanes}f64{h}", FP16, f"vcvtph2pd {longest}, {short}"
    if name == "simd_cast":
        yield name, "v>v", ".v16i32.v16f32", F, "vcvttps2dq zmm0, zmm0"
        yield name, "v>v", ".v16u32.v16f32", F, "vcvttps2udq zmm0, zmm0"
        yield name, "v>v", ".v8i32.v8f64", F, "vcvttpd2dq ymm0, zmm0"
        yield name, "v>v", ".v8u32.v8f64", F, "vcvttpd2udq ymm0, zmm0"


def assemble(texts, number):
    """The bytes of each text, with `number` for `II`."""
    with tempfile.TemporaryDirectory() as directory:
        with open(f"{directory}/a.s", "w") as f:
            f.write(".intel_syntax noprefix\n")
            for i, text in enumerate(texts):
                f.write(f".globl m{i}\nm{i}:\n" + text.replace("; ", "\n").replace("II", str(number)) + "\n")
        command = ["clang", "-c", "-target", "x86_64-unknown-linux-gnu", "-march=sapphirerapids", "-mavx512vp2intersect", "-mavx512fp16", "-mavx512bf16", f"{directory}/a.s", "-o", f"{directory}/a.o"]
        done = subprocess.run(command, capture_output=True, text=True)
        if done.returncode:
            sys.exit(done.stderr[:6000])
        dump = subprocess.check_output(["objdump", "-s", "-j", ".text", f"{directory}/a.o"], text=True)
        symbols = subprocess.check_output(["objdump", "-t", f"{directory}/a.o"], text=True)
    code = "".join(m[1].replace(" ", "") for m in re.finditer(r"^ [0-9a-f]+ ((?:[0-9a-f]+ ){1,4})", dump, re.M))
    at = {int(m[2]): int(m[1], 16) for m in re.finditer(r"^([0-9a-f]+) .* m(\d+)$", symbols, re.M)}
    places = [at[i] for i in range(len(texts))] + [len(code) // 2]
    return [code[2 * a : 2 * b] for a, b in zip(places, places[1:])]


def rounds(name):
    """The texts for the constant of `name`: does it round at all, or is there only the choice to have exceptions?"""
    exact = r"cvtt|cvtph2p[sd]|cvtps2pd|cvtss2sd|cvtsh2s[sd]|\.(min|max|getexp|getmant|reduce|rndscale|range|fixupimm|cmp|vcomi)\."
    return NO_EXCEPTIONS if re.search(exact, name) else ROUNDING


def choices(name, o):
    """The characters for the constant that chooses the instruction: one line for each."""
    if o.control is None:
        return [None]
    if o.control == "scale":
        return SCALES
    # Of the shorter vectors none can say how to round.
    short_vectors = re.search(r"\.(128|256)$", name) or "itofp.round" in name and max(o.sizes) < 512
    if short_vectors:
        return "4"
    return rounds(name)


def main():
    lines, missing = [], []
    for name, (params, result) in sorted(declarations().items()):
        o = Operands(name, params, result)
        made = [(c, instructions(name, params, result, c)) for c in choices(name, o)]
        if made[0][1] is None:
            missing.append(name)
            continue
        for c, asm in made:
            kinds = "".join(c if k is None else k for k in o.kinds)
            lines.append((name, f"{kinds}>{o.gives}", ".", "0y" if o.wide() else "0", asm))
    if missing:
        print("not made: " + " ".join(missing), file=sys.stderr)
    lines += [(name, kinds, types, f"{level}y", asm) for name, kinds, types, level, asm in [*of_64_bytes(), *of_f16()]]
    texts = [l[-1] for l in lines]
    # Once with one number and once with another, to see where it goes.
    print("made by tools/simdtab_avx512.py; do not edit")
    for (name, kinds, types, level, asm), one, two in zip(lines, assemble(texts, 1), assemble(texts, 6)):
        pairs = [(one[i : i + 2], two[i : i + 2]) for i in range(0, len(one), 2)]
        code = "".join(a if a == b else "ii" for a, b in pairs)
        assert len(one) == len(two) and code.count("ii") == asm.count("II"), (name, asm, code)
        print(name, kinds, types, level, code)


if __name__ == "__main__":
    main()
