// E0659: two files give the same name through globs, and it is used
mod a;
mod b;
use a::*;
use b::*;
fn main() {
    f(); //~
}
