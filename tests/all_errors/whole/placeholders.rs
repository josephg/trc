
struct No;
struct Un { a: No }
fn main() {
    let x = No;

    println!("{}", x);
    println!("a {x} b");
    println!("{:?} {}", 1, No);
    println!("{y}", y = No);
    print!("{:?}", No);
    println!("{:?}", Un { a: No });
    println!("{}", ());
    println!("{:1$}", x, 5);
    println!("{:5}", x);
}
