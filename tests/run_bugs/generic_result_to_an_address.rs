// `wrap` does not know whether what `made` gives comes in registers. Where it is taken in, the place for that is behind
// the pointer that the fn around it got for its own result, or a part of something else.
struct One<T>(T);
struct Behind<T> {
    before: u64,
    value: T,
    after: u8,
}
struct Big([u64; 9]);

#[inline(never)]
fn made<T>(t: T, n: &mut u32) -> T {
    *n += 1;
    t
}
#[inline(never)]
fn boxed<T>(t: T) -> Box<T> {
    Box::new(t)
}
fn wrap<T>(t: T, n: &mut u32) -> One<T> {
    One(made(t, n))
}
fn behind<T>(t: T, n: &mut u32) -> Behind<T> {
    let after = *n as u8;
    Behind { before: 7, value: made(t, n), after }
}
fn both<T: Clone>(t: T, n: &mut u32) -> (One<T>, Behind<One<T>>) {
    (wrap(t.clone(), n), behind(wrap(t, n), n))
}
fn in_box<T>(t: T) -> One<Box<T>> {
    One(boxed(t))
}

macro_rules! outer {
    ($($name:ident $t:ty;)*) => { $(
        #[inline(never)]
        fn $name(t: $t, n: &mut u32) -> (One<$t>, Behind<One<$t>>) {
            both(t, n)
        }
    )* };
}
outer! {
    of_u64 u64;
    of_u8 u8;
    of_f64 f64;
    of_f32 f32;
    of_str &'static str;
    of_string String;
    of_pair (u8, u32);
    of_option Option<u64>;
    of_big [u16; 9];
    of_unit ();
    of_dyn std::rc::Rc<dyn Fn(u8) -> u8>;
}
#[inline(never)]
fn big(n: u64) -> One<Box<Big>> {
    in_box(Big([n; 9]))
}

fn main() {
    let n = &mut 0;
    macro_rules! show {
        ($e:expr) => {
            let (a, b) = $e;
            println!("{:?} {} {:?} {}", a.0, b.before, b.value.0, b.after);
        };
    }
    show!(of_u64(1 << 40, n));
    show!(of_u8(200, n));
    show!(of_f64(2.5, n));
    show!(of_f32(-0.25, n));
    show!(of_str("text", n));
    show!(of_string("owned".to_string(), n));
    show!(of_pair((3, 4), n));
    show!(of_option(Some(5), n));
    show!(of_big([6; 9], n));
    show!(of_unit((), n));
    let (a, b) = of_dyn(std::rc::Rc::new(|x| x + 1), n);
    println!("{} {} {} {}", (a.0)(1), b.before, (b.value.0)(2), b.after);
    println!("{:?} {n}", big(8).0 .0);
}
