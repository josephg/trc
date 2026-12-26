// Which of the impls for fns fits is asked while it is not known yet what `f` is (parry3d with kiss3d).
use std::ops::Add;

#[derive(Debug)]
struct Number(u32);
struct Held<F>(F);
impl<F: Fn(&u32) -> u32> Add<F> for Number {
    type Output = Number;
    fn add(self, f: F) -> Number {
        Number(f(&self.0))
    }
}
impl<F: Fn(&u32) -> u32> Add<Held<F>> for Number {
    type Output = Number;
    fn add(self, f: Held<F>) -> Number {
        Number(f.0(&self.0))
    }
}
fn next(x: &u32) -> u32 {
    x + 1
}

fn main() {
    let mut f = None;
    for i in 0..3 {
        if i > 0 {
            let g = f.unwrap();
            println!("{:?}", Number(i) + g);
        }
        f = Some(next as fn(&u32) -> u32);
    }
}
