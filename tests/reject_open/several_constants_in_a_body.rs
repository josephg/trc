fn f<const N: u8>() {}
const W: u16 = 1;
fn main() {
    f::<1u16>(); //~ ERROR E0308
    f::<W>(); //~ ERROR E0308
    let _i = [0u8; 3u8]; //~ ERROR E0308
    f::<{ 1 - 2 }>(); //~ ERROR E0080
    f::<{ panic!() }>(); //~ ERROR E0080
    let _j: u8 = "x"; //~ ERROR E0308
}
