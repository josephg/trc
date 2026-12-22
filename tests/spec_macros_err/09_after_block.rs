// and with its block
fn main() {
    {
        macro_rules! m {
            () => { 1 };
        }
        m!();
    }
    m!();
}
