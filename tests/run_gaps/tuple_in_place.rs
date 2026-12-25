// A tuple that ends with a comma, as a field without a name: the lints that read all items got no further than its `)`.
//! Text.
#![deny(missing_docs, dead_code)]
use std::marker::PhantomData;
/// Text.
pub enum Table<R> {
    /// Text.
    Small((u8, PhantomData<R>,),),
    /// Text.
    Large((u16, [u8; 2],),),
}
struct Pair((u8,), (u16, u8,),);
fn main() {
    let t: Table<u8> = Table::Small((1, PhantomData));
    let u: Table<u8> = Table::Large((2, [3, 4]));
    for x in [t, u] {
        match x {
            Table::Small((a, _)) => println!("{a}"),
            Table::Large((a, b)) => println!("{a} {b:?}"),
        }
    }
    let p = Pair((5,), (6, 7));
    println!("{} {}", p.0.0, p.1.1);
}
