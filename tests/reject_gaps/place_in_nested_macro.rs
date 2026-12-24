// The same in a macro that another one calls, within a repetition and behind an argument.
macro_rules! outer {
    ($($name:ident = $value:expr),*) => {
        $(
            let $name = $value;
            inner!($name);
        )*
    };
}

macro_rules! inner {
    ($name:ident) => {
        let twice = $name * 2;
        let bad = twice
            .missing(); //~ ERROR
    };
}

fn main() {
    outer!(a = 1, b = 2);
}
