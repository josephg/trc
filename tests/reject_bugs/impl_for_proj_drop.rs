trait Two { type D; } impl Two for [u16; 2] { type D = Dr; } struct Dr; impl Drop for <[u16; 2] as Two>::D { fn drop(&mut self) {} } fn main() {}
