// What is lent for ever has to be there for ever, also in a fn that never comes to its end: a panic ends its variables.
fn for_ever(_: &'static u32) {}
fn maybe() -> bool {
    std::hint::black_box(false)
}
fn endless() {
    let a = 3;
    for_ever(&a); //~ ERROR `a` does not live long enough
    loop {}
}
fn panics() {
    let a = 3;
    for_ever(&a); //~ ERROR `a` does not live long enough
    panic!()
}
fn exits(a: u32) -> ! {
    let _p: &'static u32 = &a; //~ ERROR `a` does not live long enough
    std::process::exit(1)
}
fn in_branch<'a>(_: &'a u32) {
    if maybe() {
        let a = 3;
        let _p: &'a u32 = &a; //~ ERROR `a` does not live long enough
        loop {
            maybe();
        }
    }
}
fn only_used_there(v: &mut Vec<u32>) -> ! {
    let mut sum = 0;
    let first = &v[0];
    let mut all = vec![];
    loop {
        sum += *first;
        let x = sum;
        let p = &x;
        all.push(*p);
        if all.len() > 1000 {
            std::process::exit(all.iter().sum::<u32>() as i32);
        }
    }
}
fn constant() {
    for_ever(&3);
    loop {}
}
fn main() {
    if maybe() {
        endless();
        panics();
        in_branch(&1);
        constant();
        only_used_there(&mut vec![]);
    }
    exits(1)
}
