// Half a pointer in the value of a constant: nothing that a linker could write.
use std::mem::MaybeUninit;
const HALF: MaybeUninit<*const u8> = unsafe { //~ ERROR partial pointer in final value
    let p: *const u8 = &1;
    let mut q = MaybeUninit::new(std::ptr::null());
    std::ptr::copy_nonoverlapping(&raw const p as *const MaybeUninit<u8>, &raw mut q as *mut MaybeUninit<u8>, size_of::<usize>() / 2);
    q
};
fn main() { let _ = HALF; }
