// A pointer to a constant that is lent on is a constant, too, and what is made of it lasts for ever.
struct N(i32);
const C: i32 = 5;
fn number() -> &'static &'static i32 {
    &&*&1
}
fn in_parentheses() -> &'static &'static i32 {
    &&(*&2)
}
fn of_struct() -> &'static &'static N {
    &(&*&N(3))
}
fn of_constant() -> &'static &'static i32 {
    &&*&C
}
fn text() -> &'static &'static str {
    &&*"text"
}
fn main() {
    let r;
    r = &&(*"kept");
    println!("{} {} {} {} {} {r}", number(), in_parentheses(), of_struct().0, of_constant(), text());
}
