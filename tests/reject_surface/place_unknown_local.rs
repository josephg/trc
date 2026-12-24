fn main() {
    let mut v = "a".chars().collect(); //~ ERROR type annotations needed
    v.sort();
}
