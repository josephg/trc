// A closure that is asked for as `FnMut` has what it moved in behind a `&mut`: a pointer in there that is lent cannot
// be written through, though the body alone would make it an `Fn`.
fn returned(mut m: usize) -> impl FnMut() -> usize {
    let p = &raw mut m;
    move || {
        let r = &p;
        unsafe { *p = 4 }; //~ ERROR cannot assign to `*p` because it is borrowed
        unsafe { **r }
    }
}
fn boxed(mut m: usize) -> Box<dyn FnMut() -> usize> {
    let p = &raw mut m;
    Box::new(move || {
        let r = &p;
        unsafe { *p = 4 }; //~ ERROR cannot assign to `*p` because it is borrowed
        unsafe { **r }
    })
}
// This is an `Fn`: rustc does not look at what is behind a `&`.
fn plain(mut m: usize) -> usize {
    let p = &raw mut m;
    let f = move || {
        let r = &p;
        unsafe { *p = 4 };
        unsafe { **r }
    };
    f()
}
fn main() {
    println!("{} {} {}", returned(1)(), boxed(1)(), plain(1));
}
