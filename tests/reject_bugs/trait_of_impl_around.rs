// The trait of an impl is not in scope in another impl inside of it.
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

struct Square(u32);
impl shapes::Area for Square {
    fn area(&self) -> u32 {
        struct Inner(u32);
        impl Inner {
            fn go(&self) -> u32 {
                self.0.area() //~ ERROR
            }
        }
        Inner(self.0).go()
    }
}

fn main() {}
