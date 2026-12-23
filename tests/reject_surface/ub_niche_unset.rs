// E0080: the niche of an Option is not set
union U { n: (), o: Option<char> }
const X: (u8, Option<char>) = (1, unsafe { U { n: () }.o });
fn main() {}
