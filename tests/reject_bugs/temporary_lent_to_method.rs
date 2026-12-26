// A value without a name that a method borrows ends with the statement, also if a call gave one of its parts, and in any case
// if it is lent by `&mut`. Only a constant that is lent by `&` stays.
struct Edit<'a> {
    text: &'a mut String,
}
impl<'a> Edit<'a> {
    fn short(&mut self) -> &mut String {
        self.text
    }
    fn look(&self) -> &String {
        self.text
    }
}
struct Number(i32);
impl Number {
    fn change(&mut self) -> &mut i32 {
        &mut self.0
    }
    fn look(&self) -> &i32 {
        &self.0
    }
}
fn same<T>(t: T) -> T {
    t
}
fn part_of_a_call(s: &mut String) {
    let x = Edit { text: same(s) }.short(); //~ ERROR
    x.push('a');
}
fn part_of_a_method(o: Option<&mut String>) {
    let x = Edit { text: o.unwrap() }.look(); //~ ERROR
    println!("{x}");
}
fn number_to_change() {
    let x = Number(3).change(); //~ ERROR
    *x = 4;
}
fn fine(s: &mut String) {
    let x = Number(3).look();
    let n = Edit { text: same(s) }.short().len();
    let y = Some(3).as_mut().map(|x| *x);
    println!("{x} {n} {y:?}");
}
fn main() {}
