struct D; impl Drop for D { fn drop(&mut self) {} } const fn f(d: D) {} fn main() { f(D); }
