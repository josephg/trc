file! { pub k }
pub fn f() -> i32 { let only_here_1 = |only_here_2: i32| only_here_2 + k::K; only_here_1(1) }
