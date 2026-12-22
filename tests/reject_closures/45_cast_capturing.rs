fn main() {
    let k = 1i64;
    let f = (|x: i64| x + k) as fn(i64) -> i64;
}
