// A constant that points into a `const fn` that has returned: its locals are in no list any more, however many there were.
const fn dangling() -> Option<&'static i32> {
    let (a, b) = (1, 2);
    let sum = a + b;
    unsafe { Some(&*(&sum as *const i32)) }
}
const DANGLING: Option<&i32> = dangling(); //~ ERROR
static DANGLING_STATIC: Option<&i32> = dangling(); //~ ERROR
fn main() {
    println!("{DANGLING:?} {DANGLING_STATIC:?}");
}
