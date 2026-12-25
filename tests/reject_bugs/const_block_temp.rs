// What a statement within a `const` block borrows ends with it, and what is outside of the block too; only its value borrows for ever.
const fn id(x: i32) -> i32 { x }
fn main() {
    let v: i32 = const { if id(1) == 2 { let _x: &'static i32 = &id(3); } 42 };
    println!("{v}");
}
