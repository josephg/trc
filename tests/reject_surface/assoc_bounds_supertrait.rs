trait T: Iterator<Item: Copy> {} struct N; struct S; impl Iterator for S { type Item = N; fn next(&mut self) -> Option<N> { None } } impl T for S {} fn main() {}
