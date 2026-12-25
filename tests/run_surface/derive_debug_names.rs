// The names in a derived `Debug`: raw ones, up to five fields and more, tuples, enums with few and with many plain variants.
#[derive(Debug, Clone, Copy)] struct One { r#type: u8 }
#[derive(Debug)] struct Five { a: u8, bb: One, c: (), d: char, e: Option<u8> }
#[derive(Debug)] struct Seven<'a> { a: u8, b: u8, c: u8, d: u8, e: u8, f: &'a str, r#fn: Five }
#[derive(Debug)] struct Pair(u8, One);
#[derive(Debug)] struct Six(u8, u8, u8, u8, u8, u8);
#[derive(Debug)] struct Empty;
#[derive(Debug)] struct NoFields {}
#[derive(Debug)] enum Few { A, B { x: u8, r#in: u8 }, C(u8), D {}, E() }
#[derive(Debug)] enum Many { A, Bb, Ccc, D, E, r#F }
fn main() {
    let one = One { r#type: 1 };
    let five = Five { a: 1, bb: one, c: (), d: 'x', e: Some(3) };
    println!("{one:?} {five:?} {five:#?}");
    let seven = Seven { a: 1, b: 2, c: 3, d: 4, e: 5, f: "six", r#fn: five };
    println!("{seven:?} {seven:#?}");
    println!("{:?} {:?} {:#?} {:?} {:?}", Pair(1, one), Six(1, 2, 3, 4, 5, 6), Six(1, 2, 3, 4, 5, 6), Empty, NoFields {});
    println!("{:?} {:?} {:#?} {:?} {:?} {:?}", Few::A, Few::B { x: 1, r#in: 2 }, Few::B { x: 1, r#in: 2 }, Few::C(3), Few::D {}, Few::E());
    println!("{:?} {:?} {:?} {:?} {:?} {:8?}|", Many::A, Many::Bb, Many::Ccc, Many::D, Many::E, Many::F);
}
