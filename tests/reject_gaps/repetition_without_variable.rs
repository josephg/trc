macro_rules! sums {
    ($($e:expr),*) => {
        1 + $(
            2 //~ ERROR
        )*
    };
}

fn main() {
    let x = sums!(1, 2);
}
