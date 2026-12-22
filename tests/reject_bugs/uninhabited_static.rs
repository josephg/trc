enum V {} static X: V = unsafe { std::mem::transmute(()) }; fn main() {}
