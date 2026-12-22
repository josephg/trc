// E0425: a const that is off, in another const
#[cfg(off)] const C: i32 = 1;
const D: i32 = C; //~
fn main() {
    let _x = D;
}
