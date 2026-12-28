"""Random `macro_rules!` whose patterns and bodies are full of signs, and calls that fit them, or nearly. For macrofuzz.py and projectfuzz.py, which put them into other
files and crates: how the signs there become tokens must not depend on that. Every call gives a `&'static str` that says which rule it took, and with what."""

import random

SIGNS = "+ - * / % ^ ! & | && || << >> += -= *= /= %= ^= &= |= <<= >>= = == != > < >= <= @ . .. ... ..= , ; : :: -> <- => # ~ ?".split()
WORDS = ["x", "fn", "'a", "_", "r#fn", "1", "1.5", '"s"', "b'c'", "0x1f", "'c'", "self", "-", "true"]
NOT_GLUED = ("//", "/*", "##", "*/")  # comments, and what is no token in the edition of 2024
BRACKETS = ("()", "[]", "{}")


def joined(chance, tokens):
    """The text of `tokens`. Signs may stand together, which can make other tokens of them: all compilers must see the same ones."""
    text = ""
    for token in tokens:
        together = text and text[-1] in "+-*/%^!&|<>=@.,;:#~?" and token in SIGNS and (text[-1] + token[0]) not in NOT_GLUED and chance.random() < 0.3
        text += ("" if together or not text else " ") + token
    return text


def some_signs(chance, most):
    return [chance.choice(SIGNS if chance.random() < 0.75 else WORDS) for _ in range(chance.randint(1, most))]


class Rule:
    """`parts`: tokens, and `(name, kind)` for a variable. `rest`: what stands between the tokens that the rule ends with any number of, or None."""

    def __init__(self, chance, number):
        self.number = number
        self.parts, names = [], iter("abcdefg")
        for _ in range(chance.randint(1, 3)):
            self.parts += some_signs(chance, 3)
            if chance.random() < 0.7:
                self.parts.append((next(names), chance.choice(["tt", "tt", "ident", "literal"])))
        self.wrap = chance.choice(BRACKETS) if chance.random() < 0.3 else None
        self.rest = chance.choice([s for s in SIGNS if s not in "+*?/"]) if chance.random() < 0.4 else None
        self.own = some_signs(chance, 4)

    def pattern(self, chance, dollar):
        text = joined(chance, [p if isinstance(p, str) else f"{dollar}{p[0]}:{p[1]}" for p in self.parts])
        if self.wrap:
            text = self.wrap[0] + text + self.wrap[1]
        return text + (f" {dollar}({dollar}z:tt){self.rest}*" if self.rest else "")

    def body(self, chance, dollar, count):
        """`count`: the path to a macro that says each token that it gets."""
        names = [dollar + p[0] for p in self.parts if not isinstance(p, str)]
        own = joined(chance, self.own)
        said = [f'"{self.number}"', f"{count}!({own})", f"{count}!({' '.join(names)} {own})"] + [f"stringify!({n})" for n in names]
        if self.rest:
            said.append(f"{count}!({dollar}({dollar}z){self.rest}*)")
        return f"concat!({', '.join(said)})"

    def call(self, chance):
        one = {"tt": lambda: chance.choice(SIGNS + WORDS), "ident": lambda: chance.choice(["x", "y", "r#fn"]), "literal": lambda: chance.choice(["1", '"s"', "-2", "'c'", "1.5"])}
        tokens = [p if isinstance(p, str) else one[p[1]]() for p in self.parts]
        if chance.random() < 0.3:  # nearly
            i = chance.randrange(len(tokens))
            tokens[i : i + 1] = chance.choice([[], some_signs(chance, 2), [c for c in tokens[i]] if tokens[i] in SIGNS else []])
        text = joined(chance, tokens)
        if self.wrap:
            text = self.wrap[0] + text + self.wrap[1]
        if self.rest:
            rest = [one["tt"]() for _ in range(chance.randrange(4))]
            text += " " + joined(chance, [t for i, x in enumerate(rest) for t in ([self.rest] if i else []) + [x]])
        return text


class Macro:
    """`count`: the path to `COUNT` in its body. `made`: by another macro, that has its text."""

    def __init__(self, chance, name, count="count", export=False):
        self.name = name
        self.rules = [Rule(chance, i) for i in range(chance.randint(1, 4))]
        self.made = chance.random() < 0.3
        head = "#[macro_export] " if export else ""
        dollar = "$d " if self.made else "$"
        rules = "".join(f"    ({r.pattern(chance, dollar)}) => {{ {r.body(chance, dollar, count)} }};\n" for r in self.rules)
        rules += f'    ({dollar}({dollar}t:tt)*) => {{ concat!("other ", {count}!({dollar}({dollar}t)*)) }};\n'
        self.text = f"{head}macro_rules! {name} {{\n{rules}}}\n"
        if self.made:
            self.text = f"macro_rules! make_{name} {{ ($d:tt) => {{\n{self.text}}} }}\nmake_{name}!($);\n"

    def call(self, chance, path=""):
        given = chance.choice(self.rules).call(chance) if chance.random() < 0.9 else joined(chance, some_signs(chance, 5))
        left, right = chance.choice(BRACKETS)
        return f"{path}{self.name}!{left}{given}{right}"


COUNT = 'macro_rules! count { ($($t:tt)*) => { concat!($(stringify!($t), "~"),*) } }\n'


def some_macros(seed, prefix, most, **options):
    chance = random.Random(seed)
    return [Macro(chance, f"{prefix}{i}", **options) for i in range(chance.randint(1, most))]
