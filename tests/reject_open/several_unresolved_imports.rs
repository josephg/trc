use std::NotThere; //~ ERROR unresolved import
use std::collections::{HashMap, Nor, Neither}; //~ ERROR unresolved import
use missing::thing; //~ ERROR unresolved import
fn main() { let _: HashMap<u8, u8>; }
