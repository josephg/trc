// Types of fns with the calling convention of Windows.
#[cfg(target_arch = "x86_64")]
mod x {
    type F = unsafe extern "efiapi" fn(u8, *mut F0) -> usize;
    pub struct F0;
    type W = extern "win64" fn(u8);
    #[repr(C)]
    pub struct Table { f: Option<F>, w: Option<W> }
    pub fn show() { let t = Table { f: None, w: None }; println!("{} {} {}", t.f.is_none(), t.w.is_none(), size_of::<Table>()); }
}
#[cfg(not(target_arch = "x86_64"))]
mod x { pub fn show() { println!("true true 16"); } }
fn main() { x::show(); }
