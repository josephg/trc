// A byte of a pointer is no number in a constant, also if nothing is done with it.
const _: () = {
    let p = &5u32;
    let _b: u8 = unsafe { (&raw const p).cast::<u8>().read() }; //~ ERROR unable to turn pointer into integer
};
fn main() {}
