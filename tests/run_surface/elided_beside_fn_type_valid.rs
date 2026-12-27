// A lifetime in the type of a fn is none that one left out in the result can stand for.
fn by_ref<'a>(x: &u8, _f: &dyn Fn(&u8) -> &'a u8) -> u8 {
    *x
}
fn one<'a>(f: &dyn Fn(&u8) -> &'a u8) -> &u8 {
    f(&1);
    &7
}
fn two(f: &fn(&'static u8) -> &'static u8) -> &u8 {
    f(&2)
}
fn boxed<'a>(f: &Box<dyn Fn(&'a u8) -> Vec<&'static u8>>) -> &u8 {
    let _ = f;
    &9
}
fn main() {
    let f: fn(&'static u8) -> &'static u8 = |x| x;
    println!("{} {} {} {}", by_ref(&3, &|_| &4), one(&|_| &5), two(&f), boxed(&(Box::new(|_| vec![]) as _)));
}
