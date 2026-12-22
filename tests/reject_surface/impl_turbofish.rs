fn f(g: impl Fn()) {} fn main() { f::<fn()>(main); }
