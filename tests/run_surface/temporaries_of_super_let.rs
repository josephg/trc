// The temporaries of a `super let` live as long as its variables, also those that a call hides.
#![feature(super_let)]
struct Told(&'static str);
impl Drop for Told {
    fn drop(&mut self) {
        println!("drop {}", self.0)
    }
}
fn same<T>(of: T) -> T {
    of
}
fn main() {
    {
        let _kept = {
            super let within = same(&Told("in a block"));
            println!("made {}", within.0);
            within.0
        };
        println!("behind the block");
    }
    same((
        {
            super let within = same(&Told("in an argument"));
            within
        },
        println!("the other argument"),
    ));
    println!("end");
}
