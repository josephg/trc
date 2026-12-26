// A part of a value without a name is lent to a method: the value ends with the statement.
trait Itself {
    fn itself(&self) -> &Self {
        self
    }
    fn to_change(&mut self) -> &mut Self {
        self
    }
}
impl Itself for i32 {}
struct Held<T>(T);
impl Itself for Held<&i32> {}
const TWO: [i32; 2] = [1, 2];
fn both(_: &i32, _: i32) {}
fn main() {
    let (x, i) = (1, 0);
    let a = [(-x)][0].itself(); //~ ERROR temporary value dropped while borrowed
    both(a, 0);
    let b = [x][i].itself(); //~ ERROR temporary value dropped while borrowed
    both(b, 0);
    let c = Held([x]).0[0].itself(); //~ ERROR temporary value dropped while borrowed
    both(c, 0);
    let d = [1][0].to_change(); //~ ERROR temporary value dropped while borrowed
    both(d, 0);
    let e = [Held(&x)][0].itself(); //~ ERROR temporary value dropped while borrowed
    both(e.0, 0);
    let f = [x][..].first(); //~ ERROR temporary value dropped while borrowed
    both(f.unwrap(), 0);
    // These are constants, are kept by the `let`, or are used at once.
    let g = [1][0].itself();
    let h = TWO[0].itself();
    let j = &[x][0];
    both([x][0].itself(), 0);
    let k = [x][0].itself().clone();
    both(g, *h + *j + k);
}
