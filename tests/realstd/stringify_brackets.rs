// `stringify!` of fragments: a bracket and what follows it stand as they were written.
macro_rules! t { ($($t:ty),*) => { $(println!("{}", stringify!($t));)* } }
macro_rules! tt { ($($t:tt)*) => { println!("{}", stringify!($($t)*)) } }
macro_rules! e { ($($t:expr),*) => { $(println!("{}", stringify!($t));)* } }
fn main() {
    t!(Vec<()>, Box<dyn Fn(u8)>, Option<Vec<()>>, Vec<[u8; 2]>, Vec<(u8, u8)>, <Vec<()> as IntoIterator>::Item, fn(Vec<()>) -> Vec<()>, &'static [()]);
    tt!(Vec<()>, Box<dyn Fn(u8)>, Vec<() >); tt!(a() > b);
    e!(Vec::<()>::new(), f() > 2, f()>2, (1)>>2, a::<fn()>(), x as Vec<()>, (1)-2, [1]<2, (1)==2, (1) *2);
}
