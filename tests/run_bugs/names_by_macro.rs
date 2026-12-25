// `export_name` and `link_name` that a macro writes.
macro_rules! p { ($n:ident) => { concat!("my_", stringify!($n)) } }
macro_rules! r { ($n:ident) => { "abs" } }
#[export_name = p!(one)] pub extern "C" fn one() -> i32 { 7 }
extern "C" { #[link_name = r!(x)] fn q(x: i32) -> i32; #[link_name = "my_one"] fn m() -> i32; }
fn main() { println!("{} {}", unsafe { q(-3) }, unsafe { m() }); }
