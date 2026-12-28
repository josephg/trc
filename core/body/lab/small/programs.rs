//! What the tests are about. Each function is compared with what rustc says of it. Those in `drops` take nothing and
//! are run by rustc as well: the order in which their values are dropped is compared with the instructions of the
//! reader, without a panic and with one at each place that can have one.
use crate::iter::traits::iterator::Iterator;
use crate::ops::function::{Fn, FnMut, FnOnce};
use crate::option::Option::{self, None, Some};
use crate::result::Result::{self, Err, Ok};
use crate::values::{make, step, R};

pub struct Two {
    a: R,
    b: R,
}
pub struct Mixed {
    a: R,
    n: i32,
}
pub fn eat<T>(value: T) {
    step()
}
pub fn look<T>(value: &T) {
    step()
}
pub fn two() -> Two {
    Two { a: make(1), b: make(2) }
}
pub fn mixed() -> Mixed {
    Mixed { a: make(1), n: 7 }
}

pub mod plain {
    use super::*;
    pub fn sums(a: i32, b: i32) -> i32 {
        let mut x = a + b * 2;
        x -= 1;
        if x > 3 && a != b {
            -x
        } else {
            x % 7
        }
    }
    pub fn count(n: usize) -> usize {
        let mut i = 0;
        let mut sum = 0;
        while i < n {
            i += 1;
            if i == 3 {
                continue;
            }
            sum += i;
        }
        sum
    }
    pub fn walk<I: Iterator<Item = i32>>(items: I) -> i32 {
        let mut sum = 0;
        for x in items {
            sum += x;
        }
        sum
    }
    pub fn parts(p: (i32, (bool, char))) -> bool {
        let (_, (b, c)) = p;
        b || c == 'x'
    }
    pub fn ends(xs: &[i32]) -> i32 {
        match xs {
            [] => 0,
            [one] => *one,
            [a, .., b] => *a + *b,
        }
    }
    pub fn text(s: &str) -> u8 {
        match s {
            "a" => 1,
            "b" => 2,
            _ => 3,
        }
    }
    pub fn ask(x: Option<i32>) -> Option<i32> {
        let y = x?;
        Some(y + 1)
    }
    pub fn turn(x: Result<i32, bool>) -> Result<i32, bool> {
        Ok(x? * 2)
    }
    pub fn swap(a: i32, b: i32) -> (i32, i32) {
        let (mut x, mut y) = (a, b);
        (x, y) = (y, x);
        (x, y)
    }
    pub fn apply(n: i32) -> i32 {
        let add = |x| x + n;
        add(1) + add(2)
    }
    pub fn change() -> i32 {
        let mut n = 0;
        let mut more = |by: i32| n += by;
        more(1);
        more(2);
        n
    }
    pub fn unsized_one(xs: &[i32; 3]) -> &[i32] {
        xs
    }
}
pub mod drops {
    use super::*;
    pub fn end() {
        let r = make(1);
        step();
    }
    pub fn two_ends() {
        let r = make(1);
        let s = make(2);
        step();
    }
    pub fn moved() {
        let r = make(1);
        eat(r);
        step();
    }
    pub fn part() {
        let t = two();
        eat(t.a);
        step();
    }
    pub fn again() {
        let mut r = make(1);
        eat(r);
        r = make(2);
        step();
    }
    pub fn operands() {
        let t = (make(1), make(2), make(3));
        step();
    }
    pub fn block() {
        {
            let r = make(1);
            step();
        }
        let s = make(2);
        step();
    }

    // An assignment: the new value is there even if the drop of the old one panics.
    pub fn assign_made() {
        let mut x = make(1);
        x = make(2);
        step();
    }
    pub fn assign_moved() {
        let v = make(2);
        let mut x = make(1);
        x = v;
        step();
    }
    pub fn assign_field() {
        let v = make(3);
        let mut t = two();
        t.a = v;
        step();
    }
    pub fn assign_behind() {
        let v = make(2);
        let mut r = make(1);
        let x = &mut r;
        *x = v;
        step();
    }

    // What a closure takes.
    pub fn once() {
        let r = make(1);
        let f = move || eat(r);
        f();
        step();
    }
    pub fn some_left() {
        let (a, b) = (make(1), make(2));
        let f = move || {
            look(&b);
            eat(a);
            step()
        };
        f();
        step();
    }
    pub fn not_called() {
        let r = make(1);
        let f = move || eat(r);
        step();
    }
    pub fn copied() {
        let m = mixed();
        let f = move || m.n;
        f();
        step();
        eat(m.a);
        step();
    }

    // How long a temporary lives.
    pub fn statement() {
        look(&make(1));
        step();
    }
    pub fn extended() {
        let x = &make(1);
        step();
    }
    pub fn reborrowed() {
        let x = &*&&make(1);
        step();
    }
    pub fn field_of_one() {
        let x = &make(1).0;
        step();
    }
    pub fn labeled() {
        let x = 'a: { &make(1).0 };
        step();
    }
    pub fn labeled_some() {
        let x = Some('a: { &make(1).0 });
        step();
    }
    pub fn labeled_brackets() {
        let x = ('a: { (&make(1).0) });
        step();
    }
    pub fn matched() {
        let n = match make(1).0 {
            0 => 1,
            n => {
                step();
                n
            }
        };
        step();
    }
}
