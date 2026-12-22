struct R<const N: usize>(*mut u8); unsafe impl Send for R<3> {} fn s<T: Send>(_: T) {} fn main() { s(R::<3>(0 as *mut u8)); s(R::<4>(0 as *mut u8)); }
