// `let S { field: _, .. };` without a value, also with a path from a macro: how libc's `offset_of!` asks for a field.
macro_rules! offset_of { ($Ty:path, $field:ident) => {{
    #[allow(clippy::unneeded_wildcard_pattern)]
    let $Ty { $field: _, .. };
    let data = core::mem::MaybeUninit::<$Ty>::uninit();
    let ptr = data.as_ptr();
    let f = unsafe { core::ptr::addr_of!((*ptr).$field) };
    (f as usize).checked_sub(ptr as usize).unwrap()
}}; }
pub struct Q { pub z: u32, pub b: [u8; 4] }
fn a(s: crate::Q) -> usize {
    offset_of!(crate::Q, b) + s.b.len()
}
fn main() {
    let crate::Q { b: _, .. };
    let Q { z: _, b: _ }: Q;
    println!("{} {}", a(Q { z: 1, b: [0; 4] }), offset_of!(crate::Q, z));
}
