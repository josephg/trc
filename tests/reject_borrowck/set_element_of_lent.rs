// E0506
fn main() {
    let mut a = [1, 2];
    let r = &a[0];
    let i = 1;
    a[i] = a[0] + *r; //~ ERROR
    println!("{r}");
}
