// A module or a variant where a type has to be.
mod inner {
    pub enum Mode {
        Cool,
    }
}
enum Fruit {
    Apple(u8),
    Pear,
}
struct Basket {
    first: Fruit::Apple,
    all: Vec<Fruit::Pear>,
}
fn eat(fruit: Fruit::Pear) -> inner::Mode::Cool {
    loop {}
}

fn main() {}
