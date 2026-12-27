Frozen benchmark inputs. `tools/manyfiles.py COMPILER..` cuts `r100f` and `n100l` (with `--large` also `r1m` and `n1ml`) into files of about 1000 lines and compares
compilers with them. Unpack with
`for f in r30 r100 r1m r100c r100cd r100m r100n r100f n100 n100l n1ml k10 k100 m1; do xz -dc bench/inputs/$f.rs.xz > target/bench/$f.rs; done`

| File | Role | Code lines | Bytes | SHA-1 |
|---|---|---|---|---|
| `r100` | traits and generics at the rates of real Rust (SPEC 13.4) | 99,582 | 4763499 | 573cc7ed16c9ae0a3c3bf20c6c5009bef64b9b23 |
| `r1m` | the same, large | 1,049,746 | 49820985 | 0e186a14ef43ec5eca358dab0f4e79a31e411190 |
| `r30` | the same, small | 30,729 | 1447179 | ccd9cde8934757ee1cf88087f228f283e1978ac0 |
| `r100c` | `r100` plus closures at the rate of real Rust | 101,344 | 4819935 | 6899fd66ffaa0a587a9be0b2b55a5646bd47bf2a |
| `r100cd` | the same plus owning types with `Drop` impls | 103,944 | 4795734 | ed11831c76e28205d4c5f75804cfc9f5a99d4bb4 |
| `r100m` | the same plus macros (SPEC 13.4) | 98,787 | 4509135 | a7b4be2141de07cdffeb9d12a85191027d4dc3d6 |
| `r100n` | `r100m` plus floats, 128-bit integers, methods of integers and atomics, at the rates of real Rust | 99,736 | 4563079 | d0f18b3d84fa235365189caa91c9630e2aaace27 |
| `r100f` | `r100n` plus `derive(Debug)`, `println!`, `eprintln!` and `write!`, at the rates of real Rust | 100,981 | 4605672 | 21ca747a062f26fb1a7a3699f70d749c88353e1f |
| `n100` | what came after `r100`: traits with `dyn`, closures, iterators, operators, patterns, `?`, `fmt` (profile `modern`) | 114,381 lines in all | 3655742 | 2abedfd62cb6155a4ef51c02ebd915eadcc2c181 |
| `n100l` | `n100` with the `Vec`, `String`, `format!`, `Arc`, `Box<dyn Error>` of the library and `async fn`, and rates nearer to the corpus | 113,509 lines in all | 3624486 | 5c9d890e0a8ac88628bc6435d94bbf17ddd870ad |
| `k100`, `m1` | control without traits, and for comparison with older results | 100 k, 1 M | | |
| `k10` | the same, small | 10 k | | |

`n100` is for builds without `-O` only: `use` names a fn that stands behind `#[cfg(debug_assertions)]`, so with `-O` rustc rejects it, and so do we.

`target/bench/traits` (not stored here) holds trait-heavy programs: a stress test, not a basis for decisions.

`r*` come from `minigen --profile real --seed 1 --lines 30000|100000|1000000`, generator of commit 1e4a793. The current minigen no longer
reproduces `k10`, `k100` and `m1`. Do not train PGO on any of these files, or on their seeds (1-3).

`r100c` is `minigen --profile real --seed 1 --lines 100000 --closures`, `r100cd` is `minigen --profile real --seed 1 --lines 85000 --closures --drop`,
generator of commit 5208a89. They differ from `r100` in more than the additions, because all later random choices change: compare times per line, not
the files with each other. Measured and assumed rates: `tools/gen/src/extras.rs`. The last line of output of `r100cd` is the number of blocks not freed: 0.
The rule about PGO holds for these too, and for `target/bench/drop` (`minigen --profile drop --lines 20000 --uses 8 --instances 1|8 --seed 1|2|3
[--handwritten]`, not stored here).

`r100m` is `minigen --profile real --seed 1 --lines 76000 --closures --drop --macros`, generator of commit ed8cd0d; with `--handwritten` it is the same program with all
macros expanded (135,154 code lines, prints the same; `target/bench/r100m-hand.rs`, not stored here). The last line of output is 0 as for `r100cd`. `target/bench/macros`
(not stored either) holds `minigen --profile macros --lines 20000 --uses 1|8 --seed 1|2|3 [--handwritten]` as `k1-s1.rs`, `k1-s1-hand.rs` and so on. The rule about PGO holds for all of these.

`r100n` is `minigen --profile real --seed 1 --lines 76000 --closures --drop --macros --numbers`, generator of the commit that adds the file. Rates and what the corpus has: `experiments/measure/numbers.py`. As with the others,
compare it with `r100m` per line only. `minigen --profile numbers --lines 20000` has nothing but these items: a stress test, not a basis for decisions. The rule about PGO holds for both.

`r100f` is `minigen --profile real --seed 1 --lines 76000 --closures --drop --macros --numbers --prints`, generator of the commit that adds the file: 4.3 derives of `Debug` and 2.5 macros that format per
1000 code lines. All else in it is `r100n`, so here the difference of the two times is what the additions cost.

`n100` is `minigen --profile modern --seed 1 --lines 100000`, generator of the commit that adds the file. With `--lines 1000000` that generator makes `n1m` (37145134 bytes,
SHA-1 88506208273c370403a2d8bfe58062043fbc91dd), not stored here. Another program than `r100`, not `r100` plus something: compare per token only. `Vec`, `String`, `BTreeMap` and `Rc` in it are
stand-ins written in the program. Rates and what is off: EXPERIMENTS 43. `tools/featstress.py target/bench/feat` makes one program per feature, which use it far more than real code: they show what is
slow, not what matters. The rule about PGO holds for these too; the recipe trains on seed 9400.

`n100l` is `minigen --profile modern --with lib,async --seed 1 --lines 100000`, generator of the commit that adds the file, which no longer makes `n100`: its rates were corrected. Only `BTreeMap` is still a
stand-in. `n1ml` has `--lines 1000000`: 36735065 bytes, SHA-1 52c36b19ff8bd400743ab456908c28584ae160f1. `async` needs edition 2021 or later.
