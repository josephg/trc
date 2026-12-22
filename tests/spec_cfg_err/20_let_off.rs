// E0425: a variable whose `let` is off
fn main() {
    #[cfg(off)] let x = 1;
    let _y = x; //~
}
