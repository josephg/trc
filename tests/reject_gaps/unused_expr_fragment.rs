macro_rules! gone { ($x:expr) => { () } }
fn main() {
    gone!(if true { 1 + 2 } else { 3 });
    gone!(match 1 { 1 => { let = 3; } _ => {} }); //~ ERROR
}
