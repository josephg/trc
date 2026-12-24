// `stringify!` keeps the `r#` of a lifetime.
macro_rules! l { ($a:lifetime) => { stringify!($a) }; ($($a:tt)*) => { stringify!($($a)*) } }
fn main() {
    println!("{} {} {} {}", l!('r#async), l!('r#a), l!('a), stringify!('r#gen));
    println!("{}", stringify!(&'r#async str, 'r#b:'c, 'static+'r#fn, 'r#loop));
    println!("{}", l!(<'r#async,'r#b> 'r#try : 'x));
}
