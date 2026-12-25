// E0506
fn main() {
    let (mut m, mut o) = (1, 2);
    let mut p = &raw mut m;
    let mut c = || {
        let r = &p;
        p = &raw mut o; //~ ERROR
        unsafe { **r }
    };
    c();
}
