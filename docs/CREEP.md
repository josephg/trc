# What each landing cost in compile time

Kept by `tools/creep.sh --note "WHAT LANDED"`: milliseconds on simbox (minimum, PGO build with the recipe of that day), in brackets the difference to fdc9bf8, the last commit before the language features of December 2026, built and timed the same way. The programs use none of what came since, so all of it is creep. Instructions are those at `-j 1`.

| Date | Commit | Landed | empty -j1 | empty -j8 | instr | r100 -j1 | r100 -j8 | instr | k100 -j1 | k100 -j8 | instr | r1m -j1 | r1m -j8 | instr | m1 -j1 | m1 -j8 | instr |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
