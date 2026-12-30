// The bounds of a range become what is wanted of it, as the fields of a struct do.
use std::ops::Range;
use std::ptr;
unsafe fn f(p: *mut u8, r: Option<Range<*mut u8>>, q: Range<*mut u8>) {
    unsafe fn shift(block: Range<*const u8>, to: *mut u8) { ptr::copy(block.start, to, block.end.offset_from(block.start) as usize); }
    if let Some(ref r) = r { shift(r.end..q.start, r.start) } else { shift(p.add(1)..q.start, p) }
}
fn main() { let mut v = [1u8, 2, 3, 4]; let p = v.as_mut_ptr(); unsafe { f(p, None, p.add(4)..p.add(4)); f(p, Some(p..p.add(1)), p.add(2)..p) } println!("{v:?}"); }
