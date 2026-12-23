# What each landing cost in compile time

Kept by `tools/creep.sh --note "WHAT LANDED"`: milliseconds on simbox (minimum, PGO build with the recipe of that day), in brackets the difference to fdc9bf8, the last commit before the language features of December 2026, built and timed the same way. The programs use none of what came since, so all of it is creep. Instructions are those at `-j 1`.

| Date | Commit | Landed | empty -j1 | empty -j8 | instr | r100 -j1 | r100 -j8 | instr | k100 -j1 | k100 -j8 | instr | r1m -j1 | r1m -j8 | instr | m1 -j1 | m1 -j8 | instr |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2026-12-23 | 39236ef9 | all of 22 and 23 December, and the first portion of the branch lean | 0.77 (+51.0%) | 0.88 (+31.3%) | +51.0% | 51.56 (+31.1%) | 12.70 (-9.0%) | +23.9% | 38.63 (+29.3%) | 9.47 (-2.4%) | +22.5% | 551.95 (+32.0%) | 121.91 (+9.2%) | +23.7% | 376.04 (+26.3%) | 78.44 (+5.1%) | +22.7% |
| 2026-12-23 | e6653438 | Panic messages, String/Rc/Any, Error, --test, unwinding steps 1 and 2 (not used), precompiled library | 0.68 (+100.0%) | 0.85 (+70.0%) | +81.3% | 42.98 (+50.9%) | 10.56 (+47.9%) | +42.7% | 32.25 (+45.1%) | 7.60 (+42.9%) | +43.7% | 473.89 (+47.6%) | 94.40 (+42.2%) | +42.8% | 324.15 (+42.3%) | 59.35 (+39.9%) | +44.1% |
| 2026-12-24 | 62580418 | names of core, crowd, derive order, lifetimes of an impl | 0.80 (+50.9%) | 0.82 (+13.9%) | +88.0% | 54.79 (+40.3%) | 13.27 (-4.3%) | +30.2% | 40.82 (+38.9%) | 9.49 (-1.4%) | +27.2% | 588.62 (+41.8%) | 125.46 (+11.4%) | +30.2% | 401.57 (+35.8%) | 80.57 (+7.5%) | +27.2% |
| 2026-12-24 | 66683310 | unwinding step 3, output in place, places of panics, stale marks | 0.75 (+47.1%) | 0.82 (+20.6%) | +88.6% | 54.49 (+40.9%) | 12.97 (-7.4%) | +30.1% | 40.05 (+35.8%) | 9.33 (-1.1%) | +27.1% | 588.87 (+42.8%) | 126.77 (+14.5%) | +30.2% | 395.28 (+34.1%) | 79.20 (+6.4%) | +27.1% |
| 2026-12-24 | d1cc071d | real std as an option, futures unwind, less work per type | 0.78 (+47.2%) | 0.80 (+12.7%) | +90.8% | 54.79 (+40.8%) | 12.98 (-3.6%) | +30.3% | 39.83 (+35.3%) | 9.34 (-0.6%) | +27.2% | 583.28 (+41.9%) | 122.48 (+12.2%) | +29.4% | 394.60 (+33.4%) | 80.31 (+8.0%) | +27.1% |

c4f961ff took back about half of what the evening of 23 December cost in instructions: private names of the test harness in core, `T` and `text`, made every program with such a name track moves (`names_that_drop`). Look at `DERUST_DROPS=1` when all programs get slower at once. Seven upstream tests were rejected only thanks to that mistake, see HANDOVER.
