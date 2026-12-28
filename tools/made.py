"""Programs of the fuzzers that write one file, for those that take programs apart: filefuzz.py and cratefuzz.py with `--of dropfuzz,regfuzz`. Most mistakes at the
border of a file or a crate are not in the programs of tests/, which are the same each time."""

import importlib
import os
import random

PROGRAMS = 40  # for a thousand seeds each: a case is found again by its seed alone


def drops(m, seed, chance):
    m.LABELS, m.MACROS, m.CORE = (chance.random() < 0.4 for _ in range(3))
    m.CORE |= m.MACROS  # these use what comes with it
    return m.program(seed)


def futures(m, seed, chance):
    m.DROPS, m.CLOS, m.PARTS, m.MACROS = (chance.random() < 0.5 for _ in range(4))
    return m.program(seed)


MAKERS = {
    "asyncfuzz": futures,
    "dropfuzz": drops,
    "macrofuzz": lambda m, seed, _: m.Gen(seed).program(),
    "regfuzz": lambda m, seed, chance: m.join([(seed, (m.Gen if chance.random() < 0.5 else m.Layers)(seed).text())]),
    "stdfuzz": lambda m, seed, _: m.Program(seed).text(),
}


def files(names, first, folder):
    """The paths of programs that the fuzzers `names` make, for a run whose first seed is `first`."""
    paths, group = [], first // 1000
    for i in range(PROGRAMS):
        name, seed = names[i % len(names)], group * PROGRAMS + i
        path = os.path.join(folder, f"of_{name}_{seed}.rs")
        with open(path, "w") as f:
            f.write(MAKERS[name](importlib.import_module(name), seed, random.Random(seed)))
        paths.append(path)
    return paths
