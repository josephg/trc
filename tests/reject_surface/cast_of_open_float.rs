fn main() {
    let mut x = [1.5, 2.0];
    let _ = &mut x as *mut f32; //~ ERROR
}
