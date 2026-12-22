macro_rules! a1 { () => { 1 } }
#[macro_use] mod deeper;
macro_rules! a3 { () => { a2!() + 1 } }
