struct S;

macro_rules! m {
    ($n:ident) => {
        fn $n(&self) {}
    };
}

impl S {
    pub m!(f); //~ ERROR
}

fn main() {}
