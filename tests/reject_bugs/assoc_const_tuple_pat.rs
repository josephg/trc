struct S; impl S { const C2: i32 = 0; } fn main() { if let S::C2(..) = 0 {} }
