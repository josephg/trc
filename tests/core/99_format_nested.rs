// `format_args!` in `format_args!`: one text if nothing else is in it.
use std::fmt::Arguments;
fn s(a: Arguments) { println!("{:?} {a}", a.as_str()); }
macro_rules! w { ($($a:tt)*) => { s(format_args!("w {}!", format_args!($($a)*))) }; }
fn main() {
    s(format_args!("a {} b", format_args!("in"))); w!("t"); w!("{}", "lit"); w!("{}{}", 1, format_args!("x{}", 2));
    w!("n {}", std::hint::black_box(1)); let v = 3; w!("{v}"); w!("{{}}"); w!("");
    println!("{}", format_args!("{0} {0} {1}", format_args!("p"), format_args!("q")));
    println!("{:>5}|{:?}", format_args!("r"), format_args!("s"));
    for i in 0..2 { println!("{} {}", format_args!("l"), format_args!("{i}")); }
    println!("{}", { let a = format_args!("z").to_string(); a.len() });
}
