fn main() {
    let (Ok(mut a) | Err(a)) = Ok::<u8, u8>(1); //~ ERROR
    a += 1;
}
