fn main() {
    let v = vec![1, 2];
    assert!(v.iter().is_partitioned(|x| **x < 2)); //~ ERROR
}
