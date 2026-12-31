// Each wrong constant is told, and what is wrong in bodies beside them.
const A: u8 = "a"; //~ ERROR mismatched types
const B: &[u32] = &1; //~ ERROR mismatched types
static C: u16 = 1u8; //~ ERROR mismatched types
const D: u8 = 255 + 1; //~ ERROR
const E: usize = [1, 2][5]; //~ ERROR
fn f() -> u8 { D }
fn main() {
    let x: u8 = "b"; //~ ERROR mismatched types
    f();
}
