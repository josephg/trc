struct P { a: i32 }
fn f() { let mut p: P;
 p.a = 1; //~ partially assigned binding `p`
}
fn main() {}
