trait T {} impl<const N: usize> T for [u8; N] {} impl T for [u8; 3] {} fn main() { }
