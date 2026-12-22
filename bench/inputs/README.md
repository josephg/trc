Frozen benchmark inputs. The current minigen no longer reproduces them. Unpack with
`for f in k10 k100 m1; do xz -dc bench/inputs/$f.rs.xz > target/bench/$f.rs; done`
