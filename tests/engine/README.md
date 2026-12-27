# Tests of whole builds in one process

They run on simbox, with the plans of real builds that lie there, in `/scratch/dbdesign`; the compiler is `d-KIND` in that directory.

| | |
|---|---|
| `w.py KIND THREADS NAMES RUNS` | clean builds, macros and build scripts too: is the program right, how long, how much memory |
| `t.py` | the same for the libraries and the program alone |
| `ed.py KIND THREADS NAME [N..]` | the edits of `edits_NAME.py` in a process that stays; after each the program must be that of a clean build, byte for byte but for lines of `-g` |
| `rnd.py KIND THREADS NAME SEED COUNT` | the same with random edits in random crates |
| `live.py KIND THREADS NAME EDIT TIMES [perf]` | one edit again and again: time and memory |
| `bd.py A B` | where two programs differ |
| `units.py MINIGEN DIR N LINES [tree]` | the same generated code as one crate and as many, for `ovh.py` |
| `ovh.py KIND THREADS DIRS RUNS` | what the infrastructure costs: plain, engine with one crate, engine with many |
| `merge.py NAME PROGRAM`, `prune.py` | all crates below a program as modules of one; `prune.py` takes out what `one.py rustc ..` complains about. grex needs one more `*`, by hand, in itertools' `permutations.rs` |
| `one.py KIND NAME THREADS RUNS` | that crate in a single pass |
| `per.py KIND NAME JOBS RUNS` | the same program with a process per crate |
| `cyc.py KIND PLAN THREADS` | a profile by cycles, with the kernel's part |
| `mini_all.sh` | planted errors in small projects: each is told once, with any number of threads |

`ed.py` and `rnd.py` edit copies of the sources, never the registry.
