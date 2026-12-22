struct S<const N: usize>; impl Drop for S<3> { fn drop(&mut self) {} } fn main() { }
