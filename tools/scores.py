"""What the tools that test tell the scoreboard, ~/src/derust-results/scoreboard/index.html: how much of a fixed whole a compiler does right.

`tell` writes a line into $Q_SCORES, which the queue reads when the job has ended. It knows the compiler by its bytes, and so the commit; a script around a
compiler counts for nothing, nor does a run without the borrow checker, as those of
`check.py --landing`, or with other options or of a part, for which the tools don't call this. `total` is what there is to do, by the lists
of this repository: what could not be run is not right."""
import hashlib
import json
import os
import zlib

# These projects are the measure `apps`: well-known ones, chosen before anybody looked at which of them work. All 164 of tests/apps.txt take hours.
APPS = """bat clap csv eza fd-find grex hexyl hyperfine indicatif jaq just nom petgraph pulldown-cmark quick-xml rayon regex ripgrep sd serde_with syn tokei toml
zoxide""".split()


def in_sample(crate):
    """Is it in the measure `crate-tests`? A third of tests/cratetests.txt, the same crates whatever else comes into the list."""
    return zlib.crc32(crate.encode()) % 3 == 0


def tell(compiler, measure, right, total):
    path = os.environ.get("Q_SCORES")
    if not path or compiler == "rustc" or os.environ.get("DERUST_BORROWCK", "no") != "no":
        return
    with open(compiler, "rb") as f:
        digest = hashlib.sha256(f.read()).hexdigest()
    with open(path, "a") as f:
        f.write(json.dumps({"measure": measure, "right": right, "total": total, "compiler": digest}) + "\n")
