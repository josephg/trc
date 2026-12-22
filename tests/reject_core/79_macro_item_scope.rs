fn f() { macro_rules! l { () => { struct Q; } } l!(); } fn main() { let q = Q; }
