fn g(a: &u8) {} fn main() { g(&{ panic!(); }); }
