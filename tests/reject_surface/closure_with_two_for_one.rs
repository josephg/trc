fn main() {
    let v = vec![(1, "a")];
    let _n: Vec<_> = v.iter().map(|_, b| b).collect();
}
