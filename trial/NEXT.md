# Tuning of the new core: where it stopped, 29 December 2026

Branch `core-price`, 7c9130775. One thread, 9 crates, simbox (#2444): today 449 ms, new 625 ms, **+39 %**; eight threads 323 and 375 ms, **+16 %**.

What I would try next. A point is 1 % of today's time for whole crates. Measured is only what says so; the rest is guessed from profiles (`tasks.py`, 5 crates).

1. **What the reading of the machine code finds:** the new side runs about 1.8 times the instructions for bodies. Unknown, perhaps the largest.
2. **Lower only bodies that somebody wants:** lowering is 9 % of the new side's cycles; in a project a third of the bodies is wanted. Up to 8 points, but none for a single library.
3. **Build with a profile, as derust is shipped:** measured, +41 % became +36 % (#2360).
4. **Rows of items made once in the solver's form,** not out of today's tables: making rows is 4 %. 1 point for std's rows in the image, up to 5 when today's tables are gone.
5. **`Copy` and "has something to drop" as marks of types, also for types with parameters:** both questions are 5 %. 2 to 3 points.
6. **Fewer rebuilds of types when variables are put in** (`resolve`, `put_in`): 3 %. 1 to 2 points.
7. **Method lookup by number** (`func`, `traits_with`, `inherent` at the door): 1 to 2 points.
8. **Today's preparation of a body gone** (`func1` before the reader): about 1 point, the trial's own.
9. **Groups also for bodies that are read first** (`read_short`): my change did not reach them, cause not found; under 0.5.
10. **Brought nothing, not to try again:** compiling for size or with `opt-level = 2`, asking for pages in larger pieces.

Not done: the run on leaf, edits (a single body gains nothing from groups; whether they harm was not measured).
