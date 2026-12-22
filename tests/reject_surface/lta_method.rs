// E0107
struct S; impl S { fn e<'a, 'b>(self) -> &'a &'b u8 { &&1 } } fn main() { S.e::<'static>(); }
