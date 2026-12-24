fn main() {
    let mut sum = 0;
    for x in [1, 2] { sum += x; }
    let zero: u32 = 0;
    let _ = zero - 1; //~ ERROR
    let _ = sum;
}
