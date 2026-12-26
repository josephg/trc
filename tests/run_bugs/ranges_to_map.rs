// Each of these numbers is an `i128` only by what is behind it, for which the body is read again; what an impl that is
// only tried has for variables is not one of them (an example of logos).
use std::collections::HashMap;
type Environment = HashMap<String, Vec<i128>>;
fn main() {
    let env = Environment::from([
        ("NAT".to_owned(), (1..=10).collect()),
        ("EVEN".to_owned(), (2..=6).step_by(2).collect()),
        ("ODD".to_owned(), (1..=6).step_by(2).collect()),
        ("PRIME".to_owned(), vec![2, 3, 5]),
        ("POW2".to_owned(), (0..=10).map(|n| 2i128.pow(n)).collect()),
    ]);
    println!("{:?} {:?} {:?} {:?}", env["NAT"], env["EVEN"], env["ODD"], env["POW2"]);
}
