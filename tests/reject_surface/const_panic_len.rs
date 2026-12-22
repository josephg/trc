struct S([u8; { if 1 + 1 == 2 { panic!("x") } 3 }]); fn main() {}
