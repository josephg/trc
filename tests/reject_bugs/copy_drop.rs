struct D; impl Drop for D { fn drop(&mut self) {} } #[derive(Clone, Copy)] enum E { A(D), B } fn main() {}
