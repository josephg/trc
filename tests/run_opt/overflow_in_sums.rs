// The closures that add up in `sum` are written by a macro of the library, and overflow as the program does.
use std::panic::catch_unwind;
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let v = [1, i32::MAX];
    println!("{}", catch_unwind(|| v.iter().sum::<i32>()).is_err());
    println!("{}", catch_unwind(|| v.iter().copied().sum::<i32>()).is_err());
    println!("{}", catch_unwind(|| v.into_iter().sum::<i32>()).is_err());
    println!("{}", catch_unwind(|| v.iter().map(|x| *x + 1).product::<i32>()).is_err());
    println!("{}", catch_unwind(|| [2u8, 255].into_iter().sum::<u8>()).is_err());
}
