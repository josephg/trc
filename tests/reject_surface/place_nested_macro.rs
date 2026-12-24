macro_rules! m {
    () => { println!("{}", missing) } //~ ERROR cannot find value `missing`
}
fn main() { m!(); }
