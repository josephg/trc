# Polonius lab: is it too slow to be the only borrow checker?

Experiment of 24 and 25 December 2026. Code and inputs' makers: [polonius-lab/](polonius-lab/). It follows [polonius.md](polonius.md), whose advice it changes.

**No, Polonius is not too slow: on programs that NLL accepts it costs the same as NLL, so derust needs only one solver, with Polonius as the default.** In 14 larger crates (26,172 bodies, among them tokio, syn and h2) both rules take 1,075 instructions a
body. In 23 small crates it is 753 against 747. For scale: compiling a typical body takes derust about 61,000, and an earlier prototype of the same task took 6,540 with NLL and 19,600 with Polonius.

**It is the Polonius that is to ship.** The solver is compared with nightly of 24 December 2026 (`rustc 1.103.0-nightly, 9431e4e32`), and agrees with it on every body. [What nightly changed](#nightly-against-1100) is not in the algorithm but in what goes into it.

**One thing must be said plainly.** The solver is this quick because one of its steps is NLL's own rule, used as a filter: a loan that NLL lets go is never looked at by Polonius' costlier rule. So the assumption was half right. What is not needed is a second
borrow checker: it is one solver on one log, and the filter is about 70 lines, shared with the last step.

- **Where it costs more:** in functions with errors, and in those that only Polonius accepts. With one error put into each real function, the median goes from 3,173 instructions with NLL to 9,420, and the slowest 0.1 % from 0.19 M to 0.33 M.
- **The slowest function:** `parse_hdr` of http 0.2.0. It costs 0.6 M instructions as it is, about 1 % of compiling it (60 M). With an error in it, it took 76 M; now it takes 22 M, about a third of compiling it. [More on the tail](#the-slowest-functions).
- **Hard inputs:** with hundreds of loans that only Polonius accepts it is several times faster than NLL, because it takes 64 loans at once. A body made to be hard on purpose (1,024 loans, variables and blocks, all alive everywhere) costs about 1 billion
  instructions with either rule.
- **The switch:** `Rules::Nll` leaves out the last step and gives NLL's verdict, as with `-Zpolonius=off`. For four tests of 1.100.1 the log must also be written a little differently, see [below](#nightly-against-1100).
- **What it asks of the compiler:** under Polonius a lifetime wrongly taken for unused lets a wrong program through. [The list](#what-the-solver-demands-of-its-input) says what must be right, and which part of it can be checked automatically.
- **It may still move.** Stabilisation (rust-lang/rust#167995) is open and waits for rust-lang/rust#167852, about what may be assumed of an `impl Trait`; verdicts may change with it. `nightly.py` makes all comparisons again for a later nightly.
- **Not in these numbers:** finding conflicts and deriving relations, which both rules need. Writing the log costs more than solving, 3,218 instructions a body in the small crates.

## How it was measured

- **Input.** What rustc itself, nightly of 24 December 2026, found out about each body: places, uses, loans, relations between lifetimes, conflicts (`-Znll-facts`, and the dump of `-Zpolonius=next`), put into a file of numbers.
  From these a log is written, as a compiler would do, and the solver works on the log.
- **Bodies.** 6,276 of 23 small crates; 26,172 of 14 larger ones (among them tokio, syn, h2, clap_builder, serde_derive and http 0.2.0, which rustc's own Polonius is slow on); 4,148 of 928 tests: `tests/ui/nll`, `tests/ui/borrowck` and all others that
  name Polonius, as they are in the checkout of 22 December, and 13 of them once more as they were in 1.100.1; 120 of generated programs, 15 kinds in several sizes (`hard.py`); real bodies with conflicts put in (`spoil.rs`); and bodies made to be as hard as
  possible (`worst.rs`), which no program would contain.
- **Counted** is the solver alone, with everything it builds for itself. Finding conflicts and deriving relations are not in it; both rules need them alike. Writing the log is given apart.
- Instructions are from leaf, cycles from simbox with nothing else running, pinned, one layout of the binary. Differences in cycles below 5 % are therefore not proven.

## Is it right?

| check | result |
|---|---|
| solver against sets of nightly, conflict by conflict, from a run with `-Zpolonius=next`: `polab check` | 36,716 bodies, 0 differ, for Polonius (its own steps) and NLL (made from the region values of the same run) |
| the same against rustc 1.100 | 36,865 bodies, 0 differ |
| solver against a simple point-by-point version, random bodies: `polab fuzz` | every version: 120,000 or more, 0 differ |
| the same on real bodies with conflicts put in, up to 1,500 places: `polab spoil-check` | 15,384 bodies with one error, and the same with many; 372 with conflicts that only Polonius accepts; 0 differ |
| verdict by function against rustc's printed errors, tests/ui: `polab errors` | 3,597 functions; NLL 12 differ, Polonius 10; explained below, none is the solver's |

**The switch against a real run with `-Zpolonius=off`** (1.100). The 23 small crates compile with it, and all 177,872 regions of their 6,276 bodies have the same value as in the run with `next` from which our sets come.
So do 14 larger crates (syn and hashbrown in two versions each): 29,042 bodies, 784,773 regions, 0 differ. Only `proc_macro2` (161 bodies) is missing in this comparison: it did not build again with these flags.
All these crates compile, so NLL must find nothing guilty in them. It finds nothing in the 26,329 larger-crate bodies, and one body in the 6,276 small ones, explained next.

**Where the facts are stricter than rustc.** `-Znll-facts` does not list conflicts as the real check (`check_access_for_conflict` in `rustc_borrowck/src/lib.rs`) finds them. Every wrong rejection that is left comes from there, none from the solver:

| the facts say conflict | rustc's real check | seen in |
|---|---|---|
| reservation of a two-phase borrow, with a shared loan | allows it | `regex-syntax` `optimize_by_preference` (`self.keep_first_bytes(fix.len())`; a pair of small functions confirms it), `lint-no-err`, `two-phase-reservation-sharing-interference-2` |
| move, with the shallow fake loan of a match guard | leaves it to the check for moved values, which reports it | `issue-31287-drop-in-guard`, `issue-27282-move-match-input-into-guard` |
| `yield`, with every loan of a local | only in coroutines that can be moved, so not in `async` | 49 bodies of tokio and h2, corrected in our input |

Two more come with nightly: `dont-kill-shallow-borrows-on-child-writes`, where the facts still have the kills of the old rule and rustc's real check has the new one, and `through_closure_async` in `projection-arg-through-closure-164337`: rustc does print the error there, but the lab counts it for another function, probably because `pin!` brings lines of another file into the dump.

In 17 lifetimes of two bodies (`toml_edit`, `tokio`) our input takes a lifetime for alive at a few places more than nightly does. That is the safe side, and their verdicts are the same.

The other functions of tests/ui: in `mutable-borrow-behind-reference-61623` rustc has already reported E0596 at that place and, by my reading of `access_place`, keeps quiet about a second error there (not tested).
`borrowck-fn-in-const-c` (both rules) and `nll-problem-case-3-issue-21906` (NLL) count twice each, because the message and the facts name nested items differently.

**Numbers that are out of date.** Older messages gave 1,946 (NLL) and 2,239 (Polonius) instructions a body for the larger crates. The false conflicts at `yield` were in them. The table in [polonius.md](polonius.md) (6,540, 6,700, 19,600) is
from an earlier, untuned solver and an input with more false conflicts.

## Nightly against 1.100

I read all commits to `compiler/rustc_borrowck` between 1.100.1 and the checkout of 22 December. The walk itself (`src/polonius`) only had cleanups. Three changes around it change verdicts, all towards rejecting programs that are unsound:

| change | what the log needs | NLL too? |
|---|---|---|
| rust-lang/rust#163417: a check `T: 'a` that holds carries loans | a relation from each lifetime in `T` that outlives `'a`, at the place of the check | no. Written down for NLL as well, it rejects valid programs |
| rust-lang/rust#160599: an assignment ends a loan only if it conflicts with it given the kind of the loan | no kill of the shallow loan of a match guard by writing to a field behind it | yes, in nightly; no test of 1.100.1 changes |
| rust-lang/rust#161154: lifetimes in the bounds of an `impl Trait` or a projection are alive with it | more lifetimes for such variables | yes, in nightly; four tests of 1.100.1 change |

**Which verdicts differ.** In real crates none: 32,444 bodies, the same verdict for both rules. In rustc's borrow checker tests 27 of 928 print other errors about loans with `-Zpolonius=next`. In 26 nightly reports more; the other, `issue-117146`, is no
difference of the borrow checker, as nightly stops before it with an error of types. **We follow nightly in all of them.**

**The switch and the tests of 1.100.1.** All of its tests/ui that need no other crate were compiled with `-Zpolonius=off` by both versions: 20,993 runs, 58 with other errors. Four of these come from #161154:
`borrowck/alias-liveness/higher-ranked.rs`, `opaque-capture.rs`, `rpit-static.rs` and `coroutine/resume-arg-outlives.rs`. So with NLL's rules that one part, the lifetimes in the bounds, follows 1.100.1. The other 54 look like the new trait solver, moved lines
and other error codes; I judged that from the list and did not take each one apart.

**Open in rustc itself:** #164163 (two-phase borrows, unsound with both rules), #161471 (higher-ranked fn pointers, unsound with Polonius only), #164420 (only with the old trait solver), #167852 (not merged yet, may change verdicts).

To run it again: `nightly_tests.py` for the tests, then `nightly.py LAB DATE crates ui hard big old check compare`.

## The solver

It works through the loans of a body. A loan that nothing conflicts with later costs nothing. For the others it asks four questions and stops at the first "no":

1. Is a conflict before the last use of anything the loan can flow into? First in a quick form: one search for the whole body looks at each lifetime once and asks whether all of it is out of use before the first conflict. Only for loans that this does not
   clear is the last use itself found, for groups of lifetimes that flow into each other (Tarjan). A variable that was there before a loop lasts until the loop ends.
2. Is any of that alive at a conflict?
3. Is some of it alive all the way from the loan to a conflict, and does nothing kill the loan on the way? **Here NLL ends: what is left is an error.**
4. The same way once more, but a place counts only if the loan can really be there: in a lifetime that is alive at this place, reached through relations at the places where they hold. **What is left is an error of Polonius.**

- For question 4 there is one graph for all loans of the body. A node is a run of places in a block where one lifetime is alive; with both directions, all runs that touch are one node. Its circles are taken together (Tarjan), and then each 64 loans need one
  pass over what is left, a bit each.
- Loans move forwards while the lifetime is alive, and backwards too where the variance says so.
- If question 3 has cleared no more loans of a body than it has failed on (and three), it is left out for the rest of the body: question 4 then does the work for 64 at once. The verdict does not depend on it.
- Whether a variable is alive somewhere is found by looking ahead from there for its next use. Only when a body asks a lot is it worked out for the whole body.

**The switch** (`Rules::Nll`) leaves out question 4. It costs one comparison. The least that must exist for NLL's verdict is question 3, about 70 lines with the walk that question 4 uses as well.

**So is this Polonius without NLL?** One solver, one log, one set of data, yes. But question 3 is NLL's rule, used as a filter: whatever NLL lets go, Polonius lets go too. `Rules::Flow` is the same solver without it. It gives the same verdicts and
costs 4 % more on the small crates and 86 % more on the larger ones, nearly all of that in one function: `parse_hdr` in http 0.2.0 takes 22 million instructions instead of 0.6 million.

| instructions a body | NLL | Polonius | without the filter |
|---|---|---|---|
| 23 small crates, mean | 747 | 753 | 782 |
| the same, median of bodies with a conflict | 437 | 437 | 437 |
| the same, 99 % | 29,584 | 29,584 | 30,817 |
| 14 larger crates, mean | 1,075 | 1,075 | 2,000 |
| the same, median of bodies with a conflict | 426 | 426 | 426 |
| the same, 99 % | 39,994 | 39,994 | 41,888 |
| the same, largest body | 1.02 M | 1.02 M | 22 M |
| tests/ui, full of errors | 2,279 | 6,686 | 6,561 |

Cycles a body, NLL / Polonius, on simbox, pinned or alone, one layout, on the inputs of 1.100: small crates 187 / 193 and larger crates 285 / 285 if each body is solved 40 times in a row. **A compiler solves each body once, and then it is dearer:** 803 / 537
and 1,173 / 925. There NLL is only slower because it is measured first and finds nothing in the caches, so take it as 500 to 1,200 cycles for either rule and not as a gain of Polonius. Earlier texts gave only the first kind.
Instructions from leaf. Writing the log takes 3,218 instructions a body in the small crates and 4,540 in the larger ones, for either rule. The small crates' difference of 6 instructions comes from one body that is wrongly rejected because of its facts
(see above).

### The slowest functions

Real crates compile, so their functions say nothing about somebody who has just written an error. So conflicts were put into all 13,825 real functions with loans, at places where the loan is alive (`polab spoil`).

| instructions | rules | mean | median | 99 % | 99.9 % | largest | largest before |
|---|---|---|---|---|---|---|---|
| as they are | NLL | 2,287 | 421 | 39,978 | 171,659 | 1.02 M | 1.02 M |
| | Polonius | 2,290 | 421 | 39,978 | 171,771 | 1.02 M | 1.02 M |
| | without filter | 4,047 | 421 | 40,146 | 210,898 | 22.3 M | 76.2 M |
| one error in each | NLL | 6,237 | 3,173 | 53,631 | 187,590 | 1.02 M | 1.02 M |
| | Polonius | 17,396 | 9,420 | 98,596 | 329,236 | 22.3 M | 76.1 M |
| an eighth of the loans wrong | NLL | 7,919 | 3,181 | 79,958 | 352,124 | 3.8 M | 3.8 M |
| | Polonius | 19,497 | 9,483 | 157,600 | 583,245 | 5.4 M | 5.4 M |
| all loans wrong | NLL | 27,241 | 7,035 | 306,400 | 1.87 M | 16.2 M | 16.2 M |
| | Polonius | 57,216 | 20,349 | 508,925 | 2.68 M | 25.6 M | 76.5 M |
| one that only Polonius accepts (340) | NLL | 6,634 | 5,294 | 30,626 | 77,839 | 0.12 M | 0.12 M |
| | Polonius | 36,284 | 27,200 | 140,350 | 216,564 | 0.44 M | 0.46 M |

**So the filter did not hide the bad case, it only moved it:** one wrong loan in `parse_hdr` was enough to pay 76 M.

**What made it dear.** `parse_hdr` compares bytes in 13,351 blocks, but has only 65 loans. The number of loans did not matter; building the graph of question 4 did. A lifetime in the signature is equal to that of the variable which holds the argument, and rustc
writes that as two relations that hold everywhere. The graph went back and forth over them in each block, for each of three such variables.

**What was done.** Lifetimes that are equal everywhere are one lifetime in the graph: 55,271 nodes became 14,127, and 76 M became 22 M. It gives the same answers, as a loan in one of them is in all. It is done only from 30 blocks on, since below that finding
them costs more than it saves. With one error or an eighth of the loans wrong the 99 % line rises by 9 and 5 %, and the 99.9 % line falls by 13 and 24 %.

**What is left** is spread evenly, a few hundred instructions for each block and lifetime, and I see no other single step to take out. The ten largest with one error: `parse_hdr` 22.3 M, then 1.04 M, 0.83 M, 0.62 M, 0.49 M, 0.47 M, 0.44 M, 0.43 M, 0.43 M, 0.40 M.
In `parse_hdr` no place was found that only Polonius accepts; it would have to build the same graph, so expect the same cost.

**Compared with compiling it.** derust takes 144 M instructions for http 0.2.0 with `parse_hdr` and 84 M with an empty one, so about 60 M for that function, with one thread. The check is 1 % of that when the function is right, and was 127 % and is 37 % when it has an
error. For other functions this was not measured one by one.

### Hard inputs

| | NLL | Polonius |
|---|---|---|
| 387 loans that only Polonius accepts, one after another | 18.6 M | 3.7 M |
| 601 loans of that kind in a loop | 68.9 M | 7.7 M |
| lending iterator with 144 loans | 8.5 M | 5.9 M |
| 256 loans, all errors | 1.1 M | 2.3 M |
| two loans that only Polonius accepts in a body with 1,605 | 0.9 M | 1.4 M |
| made to be hard: n loans, variables and blocks, all alive everywhere, n = 128 | 15 to 17 M | 15 to 20 M |
| n = 512 | 249 to 273 M | 231 to 311 M |
| n = 1,024 | 1.0 to 1.1 G | 0.9 to 1.2 G |

Both grow with n squared here. Without a loop around it the hard body should grow like n cubed / 64 in question 4; at n = 1,024 that does not show yet (0.8 to 1.2 G). Nothing is given up or approximated. NLL's walk goes loan by loan, so it is the slower
one where many loans are guilty by its rule.

## What the solver demands of its input

Under NLL a lifetime that is wrongly taken for unused hardly matters. Under Polonius a loan passes from place to place only through lifetimes in use, so the same mistake loses the loan and lets a wrong program through.

1. Every lifetime in the type of a variable that is alive counts as in use, also those hidden in an `impl Trait` or an associated type, and those in the bounds of these. Where that is not certain: mark it as alive everywhere.
2. A drop is a use of all lifetimes that the destructor can get at. It may leave out others (`#[may_dangle]`), so uses and drops are kept apart.
3. Each relation has its place. One without a place holds everywhere. A check `T: 'a` gives relations as well, for Polonius only.
4. Each lifetime has a direction, from the variance of where it stands. Not known: both.
5. No relation, use or conflict is missing. A new value of a variable or a kill of a loan is written down only where it is certain; whether a loan is killed depends on its kind.
6. A temporary that carries a loan from one place to another is a variable, with uses. 14 of the 32,448 bodies of crates have relations through a lifetime without a variable at two places; they are not errors, but the place to look first.
7. At one place the order is: conflicts, uses, loans, relations, kills, new values.
8. Places grow through the body, a way back exists only in a loop, and a loop is one range of places.

**In doubt, say more.** In 800,000 random bodies one use, relation or direction was added, or one new value or kill left out, or one lifetime made alive everywhere. No error was ever lost, with either rule (`polab doubt`).
So every doubt in the front end has a safe side, which costs precision only.

`Log::broken()` checks 3, 4, 6, 7 and 8 as far as form goes; call it in debug builds. **1, 2 and 5 cannot be seen in the log**: a use that was forgotten looks like none. Only tests against rustc find that.
Two-phase borrows are decided where conflicts are found; the solver neither helps nor harms there. The known open holes of rustc (#161471 higher-ranked fn pointers, #164163 two-phase borrows) lie before the solver as well.

## Ideas and what they gave

Instructions a body, mean over the small crates, NLL / Polonius, unless something else is named. Every version that is counted passed the random bodies and the check on the real ones, or it says so. "Direct" was the solver without NLL's rule in front, with
the older method for question 4.

| idea | result |
|---|---|
| the prototype of the earlier research | 6,540 / 19,600 |
| three questions, the cheap ones first, 64 loans at once through the whole body | 3,383 / 3,545 |
| linked log, last use found by groups of lifetimes (Tarjan), liveness only for what is asked | 2,437 / 2,484 |
| a variable declared inside a loop does not live around it | 1,209 / 1,255. The best single idea: conflicts left after question 1 fall from 9,611 to 468 |
| question 4 for 64 loans over one graph kept for the body | lending iterator with 144 loans 410 M to 15 M; without the filter, larger crates 274,000 to 14,900 |
| NLL without question 2 | **failed**: 1,236 to 1,677. NLL keeps question 2, so that it is a fair opponent |
| ask first the variable that was alive longest | larger crates, NLL 2,007 to 1,945 |
| leave out question 3 where it mostly fails | 257 loans that are all errors: 36.9 M to 12.6 M |
| one mask of loans for each block, and pieces kept with the node | hard body with n = 1,024: 28 G to 6.3 G |
| lifetimes that are equal everywhere are one in question 4 | `parse_hdr` with one error 76 M to 22 M; done for every body, small ones paid about 1,100 instructions, so from 30 blocks on |
| Polonius without NLL's rule in front ("direct") | the same verdicts; 1,318 on the small crates, but 336 M in `parse_hdr` |

### Three directions tried side by side

Each by an agent of its own, on a branch of its own. I checked all three on every real body and on random ones. Two are taken in.

| direction, branch | result |
|---|---|
| the common case, `polonius-lab-layout`: **taken in** | 1,233 / 1,256 to 821 / 843. One plain search a body with Tarjan only for loans it does not clear brought most of it. One comparison a variable brought nothing until its rare part was moved out of line, then 11 %. Loops kept as a tree cost 3 % but remove a bad case. Questions 2 to 4 made ready only when asked: 1 %, and 17 % on the median |
| the same, two later ideas: **taken in** | what the search has seen is forgotten up to four times a body, so that fewer loans need Tarjan; and liveness by looking ahead. Together 839 / 843 to 748 / 753, larger crates 1,246 to 1,088, but the largest body 0.83 M to 1.02 M. Before them a record kept for each search was tried and given up: its median was worse |
| Polonius without the filter, `polonius-lab-dataflow`: **taken in as question 4** | one graph for all loans instead of a walk for each 64. Hard bodies with n = 1,024 from 6.3 to 9.3 G down to 0.9 to 1.2 G; tests/ui 7,750 to 5,300. Dearer in one family (`lookup_in_large`, 1.15 M to 1.8 M). **As a replacement for the filter it failed**: `parse_hdr` still took 76 M instead of 0.6 M |
| a smaller log, `polonius-lab-writing`: **not taken in** | plain lists, linked only for bodies that need it. Right on all bodies, but no gain can be shown: writing and solving 5,031 instructions a body against 4,492 for the linked log in the same job. Part of that is its test program, which feeds events in a dearer way, so it is not proven to be worse either. A first form with sweeps over the relations failed too |

### What the log should look like

The linked log of `log.rs`: each entry points to the one before of the same variable, lifetime or loan. In 76 % of the bodies of the small crates nothing in it is ever read, because nothing conflicts, so a compiler that finds no conflict is finished.
Leaving out uses before the first loan is the idea that could still pay; what it saves is not known, as our input takes most lifetimes as going both ways where rustc's output does not say.

## What to do next

1. Build from the merged solver: `ends.rs`, `solve.rs`, `follow.rs`, `flow.rs`, `live.rs` on the log of `log.rs`; `reference.rs` and `fuzz.rs` for the tests.
2. Build conflicts and kills by rustc's real rules, not from the code that makes its facts (see above).
3. Find conflicts with loans made later in the same loop. The lab is given these; a compiler that goes through a body once has to find them, and what that costs is not known.
4. Cycles with several layouts of the binary.
5. Run `nightly.py` again when #167852 or #167995 is merged.
6. If NLL is never built on its own, nothing is lost: its verdict stays available by the switch. What is lost is a second opinion. In its place there is the simple reference version (`reference.rs`), which should stay in the tests.
