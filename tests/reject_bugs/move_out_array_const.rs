#![allow(warnings)] struct N(u8); #[derive(Clone, Copy)] struct C(u8); enum E { P, Q } static S: N = N(1); static A: [N; 1] = [N(1)]; const K: [N; 1] = [N(1)]; const X: N = K[0]; fn main() {}
