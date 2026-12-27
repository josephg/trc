// `const` twice: the name of the parameter was looked for in the wrong place.
#[repr(transparent)]
pub struct List<const const N: usize>([u8; N]); //~ ERROR
fn main() {}
