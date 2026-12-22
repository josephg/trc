Frozen benchmark inputs. Unpack with
`for f in r30 r100 r1m k10 k100 m1; do xz -dc bench/inputs/$f.rs.xz > target/bench/$f.rs; done`

| File | Role | Code lines | Bytes | SHA-1 |
|---|---|---|---|---|
| `r100` | default for performance decisions: traits and generics at the rates of real Rust (SPEC 13.4) | 99,582 | 4763499 | 573cc7ed16c9ae0a3c3bf20c6c5009bef64b9b23 |
| `r1m` | the same, large | 1,049,746 | 49820985 | 0e186a14ef43ec5eca358dab0f4e79a31e411190 |
| `r30` | the same, small | 30,729 | 1447179 | ccd9cde8934757ee1cf88087f228f283e1978ac0 |
| `k100`, `m1` | control without traits, and for comparison with older results | 100 k, 1 M | | |
| `k10` | the same, small | 10 k | | |

`target/bench/traits` (not stored here) holds trait-heavy programs: a stress test, not a basis for decisions.

`r*` come from `minigen --profile real --seed 1 --lines 30000|100000|1000000`, generator of commit 1e4a793. The current minigen no longer
reproduces `k10`, `k100` and `m1`. Do not train PGO on any of these files, or on their seeds (1-3).
