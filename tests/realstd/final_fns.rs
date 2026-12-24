// Fns of a trait that no impl can replace: an object calls them itself, whatever their types are.
#![feature(final_associated_functions)]

trait Shape {
    fn area(&self) -> u32;
    final fn no_receiver() -> u32 {
        7
    }
    final fn scaled<T: Into<u32>>(&self, by: T) -> u32 {
        self.area() * by.into()
    }
    final fn larger(&self, other: &Self) -> bool {
        self.area() > other.area()
    }
    final fn same(&self) -> &Self {
        self
    }
    final fn size(&self) -> usize {
        size_of_val(self)
    }
    fn name(&self) -> String;
}

struct Square(u32);
struct Pair(u64, u64);

impl Shape for Square {
    fn area(&self) -> u32 {
        self.0 * self.0
    }
    fn name(&self) -> String {
        "square".into()
    }
}
impl Shape for Pair {
    fn area(&self) -> u32 {
        (self.0 * self.1) as u32
    }
    fn name(&self) -> String {
        "pair".into()
    }
}

fn main() {
    let shapes: [&dyn Shape; 2] = [&Square(3), &Pair(2, 5)];
    for s in shapes {
        println!("{} {} {}", s.name(), s.area(), s.scaled(2u8));
        println!("{} {} {}", s.larger(shapes[0]), s.same().name(), s.size());
    }
    println!("{} {}", <Square as Shape>::no_receiver(), Pair(1, 1).size());
}
