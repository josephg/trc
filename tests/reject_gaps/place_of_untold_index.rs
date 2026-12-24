// Nothing says what is indexed: told at the variable.
fn main() {
    let x = &Default::default(); //~ ERROR
    x[1];
    let _: &Vec<()> = x;
}
