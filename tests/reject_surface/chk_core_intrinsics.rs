fn main() { let _ = std::intrinsics::const_eval_select((), a, a); } const fn a() {}
