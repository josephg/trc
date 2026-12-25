// The arms before one that is a `Box<dyn ..>` become one, too; so do the elements of an array.
mod marc {
    use std::fmt::Debug;
    use std::sync::Arc;
    fn d() -> Arc<dyn Debug> {
        Arc::new(2)
    }
    fn f(n: u8) -> Arc<dyn Debug> {
        let a = match n {
            0 => Arc::new("x"),
            1 => d(),
            _ => Arc::new(7),
        };
        a
    }
    pub fn main() {
        println!("{:?} {:?} {:?}", f(0), f(1), f(2));
    }
}
mod pinbox {
    use std::fmt::Debug;
    use std::pin::Pin;
    fn d() -> Pin<Box<dyn Debug + Send>> {
        Box::pin(2)
    }
    pub fn main() {
        for n in 0..2 {
            let a = match Some(n) {
                Some(1) => Box::pin("x"),
                _ => d(),
            };
            println!("{:?}", a);
        }
    }
}
mod clos {
    pub fn main() {
        for n in 0..2 {
            let b: Box<dyn Fn(u8) -> u8> = Box::new(|x| x);
            let a = if n == 0 { Box::new(|x: u8| x + 1) } else { b };
            println!("{:?}", a(1));
        }
    }
}
mod captured {
    use std::fmt::Debug;
    pub fn main() {
        for n in 0..2 {
            let s = String::from("own");
            let d: Box<dyn Debug> = Box::new(1);
            let c = move || {
                let a = if n == 0 { Box::new(s) } else { d };
                format!("{a:?}")
            };
            println!("{}", c());
        }
    }
}
mod nested {
    use std::fmt::Debug;
    use std::rc::Rc;
    fn d() -> Rc<dyn Debug> {
        Rc::new(5)
    }
    pub fn main() {
        for n in 0..4 {
            let a = match n {
                0 => match n + 1 {
                    1 => Rc::new('c'),
                    _ => d(),
                },
                1 => {
                    let x = if n > 5 { Rc::new([1]) } else { d() };
                    x
                }
                2 => Rc::new(()),
                _ => d(),
            };
            println!("{a:?}");
        }
    }
}
mod generic {
    use std::fmt::Debug;
    fn g<T: Debug + 'static>(t: T, d: Option<Box<dyn Debug>>) -> String {
        let a = match d {
            None => Box::new(t),
            Some(d) => d,
        };
        format!("{a:?}")
    }
    pub fn main() {
        println!("{} {}", g(1, None), g('c', Some(Box::new("x"))));
    }
}
mod arg {
    use std::fmt::Debug;
    fn show(a: Box<dyn Debug>) {
        println!("{a:?}")
    }
    pub fn main() {
        for n in 0..2 {
            let d: Box<dyn Debug> = Box::new(1);
            show(if n == 0 { Box::new("s") } else { d });
            let d: Box<dyn Debug> = Box::new(1);
            println!("{:?}", if n == 0 { Box::new("s") } else { d });
        }
    }
}
mod dropd {
    struct D(u8);
    impl Drop for D {
        fn drop(&mut self) {
            println!("drop {}", self.0);
        }
    }
    trait T {
        fn t(&self) {}
    }
    impl T for D {}
    pub fn main() {
        for n in 0..3 {
            let d: Box<dyn T> = Box::new(D(10 + n));
            let a = match n {
                0 => Box::new(D(n)),
                1 => {
                    let x = D(7);
                    Box::new(x)
                }
                _ => d,
            };
            a.t();
            println!("end");
        }
    }
}
mod elements {
    use std::fmt::Debug;
    use std::rc::Rc;
    pub fn main() {
        let d: Box<dyn Debug> = Box::new(1);
        let s = String::from("own");
        let a = [Box::new(s), Box::new(String::new()), d, Box::new(String::from("last"))];
        println!("{a:?}");
        let d: Rc<dyn Debug> = Rc::new('c');
        println!("{:?} {:?}", [Rc::new(1), d.clone()], vec![Rc::new(2), d]);
    }
}
fn main() {
    marc::main();
    pinbox::main();
    clos::main();
    captured::main();
    nested::main();
    generic::main();
    arg::main();
    dropd::main();
    elements::main();
}
