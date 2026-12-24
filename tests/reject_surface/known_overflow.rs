fn main() {
    let most: u8 = 255;
    let same = most;
    let _ = same + 1; //~ ERROR
}
