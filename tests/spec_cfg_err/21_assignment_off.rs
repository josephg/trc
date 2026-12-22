// E0425: a variable that a cfg_attr removes
fn main() {
    #[cfg_attr(all(), cfg(any()))] let x = 1;
    let _y = x; //~
}
