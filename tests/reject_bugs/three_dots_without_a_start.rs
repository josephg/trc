// edition: 2018
// Until 2021 `a...b` is a pattern, `...b` never was one.
fn main() {
    match 3 {
        0...2 => {}
        ...7 => {} //~ ERROR
        _ => {}
    }
}
