# What each landing cost in compile time

Kept by `tools/creep.sh --note "WHAT LANDED"`: milliseconds on simbox (minimum, PGO build with the recipe of that day), in brackets the difference to fdc9bf8, the last commit before the language features of December 2026, built and timed the same way. The programs use none of what came since, so all of it is creep. Instructions are those at `-j 1`.

| Date | Commit | Landed | empty -j1 | empty -j8 | instr | r100 -j1 | r100 -j8 | instr | k100 -j1 | k100 -j8 | instr | r1m -j1 | r1m -j8 | instr | m1 -j1 | m1 -j8 | instr |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2026-12-23 | 39236ef9 | all of 22 and 23 December, and the first portion of the branch lean | 0.77 (+51.0%) | 0.88 (+31.3%) | +51.0% | 51.56 (+31.1%) | 12.70 (-9.0%) | +23.9% | 38.63 (+29.3%) | 9.47 (-2.4%) | +22.5% | 551.95 (+32.0%) | 121.91 (+9.2%) | +23.7% | 376.04 (+26.3%) | 78.44 (+5.1%) | +22.7% |
