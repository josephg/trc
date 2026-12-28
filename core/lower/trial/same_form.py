#!/usr/bin/env python3
"""The form of the instructions stands twice until core/lower is in the compiler: in lower/src/ir.rs and in the compiler's ir.rs, op.rs, glob.rs and
places.rs. This compares the two, and fails if they differ in the kinds, what these do, or a number that both name."""
import os, re, sys
CORE = os.path.abspath(os.path.dirname(__file__) + "/../.."); read = lambda p: open(f"{CORE}/{p}").read()
ours, ir, op, places = read("lower/src/ir.rs"), read("src/ir.rs"), read("src/op.rs"), read("src/places.rs"); bad = []; compared = 0
def same(what, a, b):
    global compared
    compared += 1
    if a != b: bad.append(f"{what}: core/lower has {a}, the compiler {b}")
def const(text, name):
    m = re.search(rf"const {name}: \w+ = ([^;]+);", text)
    if not m: bad.append(f"{name} is not found"); return None
    return eval(re.sub(r"\bas \w+", "", m[1]).replace("u32::MAX", str(2**32 - 1)).replace("u16::MAX", str(2**16 - 1)).replace("i32::MAX", str(2**31 - 1)), {}, NAMES)
NAMES = {"BRANCH": 1 << 14, "PM_LO": 1, "PM_HI": 2, "PM_PTR": 3}
kinds = re.findall(r"(\w+) (\w+)", re.search(r"\nops! \{(.*?)\n\}", ours, re.S)[1])
theirs = [(m[1], m[2]) for m in re.finditer(r"^    ([A-Z][A-Z0-9]*) +\w+ +\w+ +(\w+)$", re.search(r"\nops! \{(.*?)\n\}", op, re.S)[1], re.M)]
same("the kinds of instructions, in order, and what they do", kinds, theirs)
def part(text, mod): return re.search(rf"mod {mod} \{{(.*?)\n\}}", text, re.S)[1]
for mod, name, other, text in (("goes", "BRANCH", "BRANCH", part(ir, "says")), ("goes", "MOST", "MOST", part(ir, "says")), ("goes", "LOCAL", "LOCAL", part(ir, "says")), ("goes", "ARG", "ARG", part(ir, "says")), ("goes", "NEAR", "NEAR", part(ir, "says")),
        ("left", "OF_CALLEE", "DF_ONCE", ir), ("left", "IF_FLAG", "DF_FLAG", ir), ("left", "PARTS", "DF_OPEN", ir), ("left", "DEAD", "ST_DEAD", ir), ("left", "LIVE", "ST_LIVE", ir),
        ("local", "MEMORY", "MEM", ir), ("local", "DROP_FLAG", "DFLAG", ir), ("local", "OWNED", "OWNED", ir), ("local", "TO_THE_END", "TO_THE_END", ir),
        ("told", "OPERATOR", "OP", part(places, "pn")), ("told", "NEGATE", "NEG", part(places, "pn")), ("told", "INDEX", "INDEX", part(places, "pn")), ("told", "CALL", "CALL", part(places, "pn")), ("told", "MAYBE_CALL", "MAY", part(places, "pn"))):
    same(f"{mod}::{name} and {other}", const(part(ours, mod), name), const(text, other))
for name, other in (("RESULT_AT_ADDRESS", "GRET"), ("GENERIC", "GENF")): same(f"{name} and {other}", const(ours, name), const(ir, other))
same("Node::FROM and N_FROM", const(ours, "FROM"), const(ir, "N_FROM")); same("Node::TO and N_TO", const(ours, "TO"), const(ir, "N_TO"))
for name, bits in ("LOW", "PM_LO"), ("HIGH", "PM_HI"), ("BY_INSTANCE", "PM_PTR"): same(f"param::{name} and {bits}", const(part(ours, "param"), name), const(ir, bits) << 30)
for i, name in enumerate(("TMP", "LOC", "IMM", "BIG", "ADDR", "OBJ")): same(f"the kind {name} of an operand", i, const(ir, name))
def fields(text, name): return re.findall(r"^    pub(?:\(crate\))? (\w+): ([\w; \[\]]+),", re.search(rf"pub struct {name} \{{(.*?)\n\}}", text, re.S)[1], re.M)
same("the fields of an instruction", [n for n, _ in fields(ours, "Inst")], [n for n, _ in fields(ir, "Inst")])
same("the fields of a local", [n for n, _ in fields(ours, "Local")][:-1], [n for n, _ in fields(ir, "Local")][:-1])
print("\n".join(bad)); print(f"compared {compared} things and {len(kinds)} kinds of instructions, {len(bad)} differ"); sys.exit(bool(bad) or compared < 30 or len(kinds) < 80)
