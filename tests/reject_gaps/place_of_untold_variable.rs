fn main() {
    let mut list = Default::default(); //~ ERROR
    println!("before");
    list.push(1);
}
