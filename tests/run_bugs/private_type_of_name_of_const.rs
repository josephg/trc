// A path before a `{` names the constant; the type of that name, which its module only imports, is no error (bitflags beside an enum).
#[derive(Debug)]
pub enum Range { Full }
fn by_name(name: &str) -> Option<Range> {
    mod names {
        #[allow(unused_imports)]
        use super::*;
        #[allow(non_upper_case_globals)]
        pub(super) const Range: &str = "Range";
    }
    if name == names::Range { return Some(Range::Full); }
    match names::Range { "x" => None, n if n == name => None, _ => None }
}
fn main() { println!("{:?} {:?}", by_name("Range"), by_name("x")); }
