// A method borrows an element of a constant for ever, also where the index has to be worked out, in parentheses or not.
trait Itself {
    fn itself(&self) -> &Self {
        self
    }
}
impl Itself for i32 {}
const TWENTY: i32 = 20;
const LIST: [i32; 3] = [1, 2, 3];
fn by_constant() -> &'static i32 {
    (LIST[TWENTY as usize - 19]).itself()
}
fn by_sum() -> &'static i32 {
    (LIST[1 + 1]).itself()
}
fn of_literal() -> &'static i32 {
    ([5; 3][TWENTY as usize - 20]).itself()
}
fn by_variable(i: usize) -> &'static i32 {
    (LIST[i]).itself()
}
fn kept() -> &'static i32 {
    let r = (LIST[0 + 1]).itself();
    r
}
fn main() {
    println!("{} {} {} {} {}", by_constant(), by_sum(), of_literal(), by_variable(0), kept());
}
