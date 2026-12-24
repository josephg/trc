// A trait of a glob import is in scope as long as its name is not taken in that module.
mod a {
    pub trait T {
        fn m(&self) -> u32 {
            7
        }
    }
    impl T for u8 {}
}

mod in_a_block {
    use crate::a::*;
    pub fn f() -> u32 {
        #[allow(dead_code)]
        struct T;
        0u8.m()
    }
}

mod by_a_block {
    use crate::a::*;
    pub struct T;
    pub fn f() -> u32 {
        use crate::a::*;
        0u8.m()
    }
}

mod parameter {
    use crate::a::*;
    pub fn f<T>(_: T) -> u32 {
        0u8.m()
    }
}

mod renamed {
    use crate::a::T as _;
    #[allow(unused_imports)]
    use crate::a::*;
    pub struct T;
    pub fn f() -> u32 {
        0u8.m()
    }
}

mod value {
    use crate::a::*;
    #[allow(non_snake_case)]
    pub fn T() -> u32 {
        0u8.m()
    }
}

fn main() {
    let _ = (by_a_block::T, renamed::T);
    println!("{} {} {}", in_a_block::f(), by_a_block::f(), parameter::f(1));
    println!("{} {}", renamed::f(), value::T());
}
