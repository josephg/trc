#![crate_type = "lib"]
macro_rules! myattr { attr() {} => {} } //~ ERROR
