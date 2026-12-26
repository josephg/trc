// The trait of an impl is in scope in its fns without an import, and also in the fns inside of these (faer).
mod shapes {
    pub trait Area {
        fn area(&self) -> u32;
    }
    impl Area for u32 {
        fn area(&self) -> u32 {
            *self * *self
        }
    }
}

struct Plain(u32);
impl shapes::Area for Plain {
    fn area(&self) -> u32 {
        self.0.area()
    }
}

struct Nested(u32);
impl shapes::Area for Nested {
    fn area(&self) -> u32 {
        fn outer<T: Copy>(side: u32, _: T) -> u32 {
            fn inner(side: u32) -> u32 {
                (|| side.area() + 1)()
            }
            inner(side) + side.area()
        }
        outer(self.0, ())
    }
}

struct Module(u32);
impl shapes::Area for Module {
    fn area(&self) -> u32 {
        mod within {
            pub fn go(side: u32) -> u32 {
                side.area() + 2
            }
        }
        within::go(self.0)
    }
}

fn main() {
    println!("{} {} {}", shapes::Area::area(&Plain(2)), shapes::Area::area(&Nested(3)), shapes::Area::area(&Module(4)));
}
