// All that is wrong with declarations is told, and nothing that only follows from it.
struct First(NotThere); //~ ERROR cannot find
struct Second { a: NorThis } //~ ERROR cannot find
fn third(x: Neither) {} //~ ERROR cannot find
const FOURTH: usize = 4;
type Fifth = Vec<FOURTH>; //~ ERROR constant provided when a type was expected
static SIXTH: &dyn Fn(&_) = &|_: &u8| {}; //~ ERROR the placeholder `_` is not allowed
const SEVENTH: [u8; _] = [1]; //~ ERROR the placeholder `_` is not allowed
impl std::ops::AddAssign for u8 { //~ ERROR only traits defined in the current crate
    fn add_assign(&self, other: Self) {}
}
fn main() {}
