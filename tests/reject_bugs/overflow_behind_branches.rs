// Whatever comes before, branches among them: it is sure that this is got to, and that it overflows.
fn show(_: u32) {}
fn behind_a_branch() {
    let n = 2;
    if n == 3 {
        return;
    }
    let x = 1u8;
    show((x >> 9) as u32); //~ ERROR
}
fn behind_a_loop(mut n: u32) {
    while n < 5 {
        n += 1;
    }
    let y = 0;
    show(5 / y); //~ ERROR
}
fn of_a_known_value() {
    let x: u8 = -1 as i32 as u8;
    show((x >> 20) as u32); //~ ERROR
}
fn never_got_to() {
    let n = 0;
    if n != 0 {
        show(1 / n);
    }
    let one = 1;
    if one == 1 {
        return;
    }
    let y = 0;
    show(5 / y);
}
fn main() {}
