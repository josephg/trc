// E0603: a private fn of another file
mod a;
fn main() {
    a::f(); //~
}
