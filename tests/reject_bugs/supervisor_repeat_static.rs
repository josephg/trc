#[derive(Clone)] struct K(u8); static S: K = K(1);
fn main() { let a = [S; 2]; }
