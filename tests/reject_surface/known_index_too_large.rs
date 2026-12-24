fn main() {
    let (a, i) = ([1, 2, 3], 1);
    let at = 3;
    let _ = a[i] + a[at]; //~ ERROR
}
