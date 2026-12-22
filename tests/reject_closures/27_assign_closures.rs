fn main() {
    let k = 1;
    let mut f = || k;
    f = || k + 1;
}
