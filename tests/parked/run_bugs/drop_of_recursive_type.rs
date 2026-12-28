// flags: -W if-let-rescope -W rust-2021-incompatible-closure-captures
// Does it matter when a value is dropped? For a type that holds boxes of itself that question had no end.
#![allow(dead_code)]
use std::cell::RefCell;

enum Expr {
    Number(u32),
    Sum(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
}

struct Loud(Option<Box<Loud>>);
impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop");
    }
}

fn parse(of: u32) -> Result<Expr, Expr> {
    match of {
        0 => Err(Expr::List(vec![])),
        n => Ok(Expr::Sum(Box::new(Expr::Number(n)), Box::new(Expr::Number(1)))),
    }
}

fn value(e: &Expr) -> u32 {
    match e {
        Expr::Number(n) => *n,
        Expr::Sum(a, b) => value(a) + value(b),
        Expr::List(l) => l.iter().map(value).sum(),
    }
}

fn main() {
    for i in 0..2 {
        if let Expr::Sum(a, _) = parse(i).as_ref().unwrap_or_else(|e| e) {
            println!("sum {}", value(a));
        } else {
            println!("none");
        }
    }
    let both = (Expr::Number(7), RefCell::new(1));
    let first = move || value(&both.0);
    println!("{}", first());
    if let Some(l) = &Loud(Some(Box::new(Loud(None)))).0 {
        println!("inner {}", l.0.is_none());
    } else {
        println!("no inner");
    }
}
