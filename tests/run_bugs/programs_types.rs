// What the types of real programs asked of inference: each module is one case.
#![allow(warnings)]
#![recursion_limit = "256"]
mod chain_of_slices {
    use std::borrow::Cow;
    fn f(r: u8, c: &Cow<'_, [u8]>, v: &Vec<u8>) -> usize {
        let b = if r == 0 {
            c
        } else if r == 1 {
            &[]
        } else {
            &c[1..]
        };
        let d = match r {
            0 => v,
            1 => &[] as &[u8],
            _ => &v[1..],
        };
        b.len() * 10 + d.len()
    }
    pub fn main() {
        let c = Cow::Borrowed(&[1, 2, 3][..]);
        let v = vec![1, 2, 3, 4];
        println!("{} {} {}", f(0, &c, &v), f(1, &c, &v), f(2, &c, &v));
    }
}

mod casts_to_wide {
    #[repr(transparent)]
    struct I([u8]);
    #[repr(transparent)]
    struct J(str);
    fn a(c: &[u8]) -> &I {
        unsafe { &*(c as *const _ as *const _) }
    }
    fn b(c: &mut [u8]) -> &mut I {
        unsafe { &mut *(c as *mut _ as *mut _) }
    }
    fn d(c: &[u8]) -> *const I {
        c as *const _ as *const _
    }
    fn e(c: &str) -> &J {
        let p = c as *const str as *const _;
        unsafe { &*p }
    }
    fn f(c: &u8) -> &i8 {
        unsafe { &*(c as *const _ as *const _) }
    }
    pub fn main() {
        println!(
            "{} {} {} {} {}",
            a(&[1]).0.len(),
            b(&mut [1, 2]).0.len(),
            unsafe { &*d(&[1, 2, 3]) }.0.len(),
            &e("abcd").0,
            f(&255)
        );
    }
}

mod borrow_of_array {
    trait Bor<T: ?Sized> {
        fn b(&self) -> &T;
    }
    macro_rules! d { ($($t:ty),*) => { $(impl Bor<$t> for $t { fn b(&self) -> &$t { self } })* } }
    d!(u8, u32, str);
    macro_rules! arr {
        ($t:ty) => {
            impl<const N: usize> Bor<[$t; N]> for [$t; N] {
                fn b(&self) -> &[$t; N] {
                    self
                }
            }
            impl<const N: usize> Bor<[$t]> for [$t; N] {
                fn b(&self) -> &[$t] {
                    self
                }
            }
        };
    }
    arr!(u8);
    impl Bor<str> for &str {
        fn b(&self) -> &str {
            self
        }
    }
    struct M<K>(Vec<K>);
    impl<K> M<K> {
        fn get<T: ?Sized + Eq>(&self, k: &T) -> bool
        where
            K: Bor<T>,
        {
            self.0.iter().any(|x| x.b() == k)
        }
    }
    pub fn main() {
        println!("{} {}", M(vec![[1u8, 2, 3]]).get(&[1, 2, 3]), M(vec!["a"]).get("b"));
    }
}

mod loop_item_later {
    trait Arb: Sized {
        fn arb(g: &mut u8) -> Self;
    }
    impl Arb for u8 {
        fn arb(g: &mut u8) -> u8 {
            *g += 1;
            *g
        }
    }
    impl<T: Arb> Arb for Vec<T> {
        fn arb(g: &mut u8) -> Self {
            vec![T::arb(g), T::arb(g)]
        }
    }
    struct I {
        keys: Vec<u8>,
        p: Vec<u8>,
    }
    pub fn main() {
        let g = &mut 0;
        let keys = Arb::arb(g);
        let mut values = vec![];
        for _ in &keys {
            values.push(Arb::arb(g))
        }
        let i = I { keys, p: values };
        println!("{:?} {:?}", i.keys, i.p);
    }
}

mod shared_self {
    use std::{future::Future, sync::Arc};
    struct P(u8);
    impl P {
        fn close(self: &Arc<Self>) -> impl Future<Output = u8> + '_ {
            async move { self.0 }
        }
        fn me(self: &Arc<Self>) -> Box<dyn Fn() -> u8 + '_> {
            Box::new(|| self.0)
        }
    }
    pub fn main() {
        let p = Arc::new(P(3));
        let _ = p.close();
        println!("{}", p.me()());
    }
}

mod loop_in_closure {
    use std::borrow::Cow;
    fn new<'a>(i: usize, l: impl Into<Cow<'a, [u8]>>) -> usize {
        i + l.into().len()
    }
    pub fn main() {
        let mut n = 0;
        let mut render = |lines| -> Result<(), ()> {
            for line in lines {
                n += new(0, line);
            }
            Ok(())
        };
        let v: Vec<Vec<u8>> = vec![vec![1], vec![2, 3]];
        render(v.iter()).unwrap();
        println!("{n}");
    }
}

mod ordering_of_refs {
    fn f(v: &Vec<u8>, inp: &[u8]) -> (bool, bool) {
        (inp > v, inp >= v)
    }
    pub fn main() {
        println!("{:?}", f(&vec![1, 2], &[1, 3]));
    }
}

mod key_told_later {
    use std::collections::BTreeMap;
    type Map<K, V> = BTreeMap<K, V>;
    trait De: Sized {
        fn de(s: &str) -> Self;
    }
    impl De for String {
        fn de(s: &str) -> Self {
            s.into()
        }
    }
    impl De for u8 {
        fn de(s: &str) -> Self {
            s.len() as u8
        }
    }
    struct M(u8);
    impl M {
        fn key<K: De>(&mut self) -> Result<Option<K>, ()> {
            self.0 += 1;
            Ok(if self.0 < 4 {
                Some(K::de(["a", "b", "c", "d"][self.0 as usize]))
            } else {
                None
            })
        }
        fn val<V: De>(&mut self) -> Result<V, ()> {
            Ok(V::de("abc"))
        }
    }
    const F: &[&str] = &["a", "b"];
    struct V;
    impl V {
        const FIELDS: &'static [&'static str] = &["b", "x"];
    }
    fn go(mut map: M) -> Result<u8, ()> {
        let mut dict: Map<String, u8> = Map::new();
        let mut id: Option<u8> = None;
        let mut raw: Option<String> = None;
        while let Some(key) = map.key()? {
            if key == V::FIELDS[0] {
                id = Some(map.val()?);
            } else if key == V::FIELDS[1] {
                raw = Some(map.val()?);
            } else {
                dict.insert(key, map.val()?);
            }
        }
        println!("{dict:?} {id:?} {raw:?}");
        Ok(1)
    }
    pub fn main() {
        go(M(0)).unwrap();
    }
}

mod loop_over_opaque {
    trait Parse: Sized {
        fn parse(s: &str) -> Result<Self, String>;
    }
    struct Arg(String);
    impl Parse for Arg {
        fn parse(s: &str) -> Result<Self, String> {
            Ok(Arg(s.into()))
        }
    }
    struct Sub(&'static str);
    impl Sub {
        fn args<T: Parse>(self) -> Result<impl IntoIterator<Item = T>, String> {
            self.0.split(',').map(T::parse).collect::<Result<Vec<T>, _>>()
        }
    }
    trait Apply {
        fn apply(&mut self, a: Arg) -> Result<(), String>;
        fn sub(&mut self, s: Sub) -> Result<(), String> {
            for arg in s.args()? {
                self.apply(arg)?;
            }
            Ok(())
        }
    }
    struct C(Vec<String>);
    impl Apply for C {
        fn apply(&mut self, a: Arg) -> Result<(), String> {
            self.0.push(a.0);
            Ok(())
        }
    }
    pub fn main() {
        let mut c = C(vec![]);
        c.sub(Sub("a,b")).unwrap();
        println!("{:?}", c.0);
    }
}

mod tuple_in_closure {
    pub fn main() {
        let mut l = Vec::new();
        let s = 5usize;
        let n = l.last().filter(|(n, _)| s > n + 1).is_some();
        l.push((3usize, 'a'));
        let m = l.last().filter(|(n, _)| s > n + 1).is_some();
        println!("{n} {m}");
    }
}

mod equal_references {
    use std::cell::Cell;
    struct De<'a> {
        n: u8,
        prev: Cell<Option<&'a De<'a>>>,
        next: Cell<Option<&'a De<'a>>>,
    }
    impl<'a> std::cmp::PartialEq for De<'a> {
        fn eq(&self, o: &Self) -> bool {
            self.n == o.n
        }
    }
    fn f<'a>(c: &'a De<'a>, o: &'a De<'a>) -> u8 {
        let mut n = 0;
        let mut p = c.prev.get();
        while let Some(d) = p {
            if d == o {
                break;
            }
            n += 1;
            p = d.prev.get();
        }
        n
    }
    pub fn main() {
        let a = De {
            n: 1,
            prev: Cell::new(None),
            next: Cell::new(None),
        };
        let b = De {
            n: 2,
            prev: Cell::new(Some(&a)),
            next: Cell::new(None),
        };
        println!("{}", f(&b, &a));
    }
}

mod closure_gives_object {
    trait IR {
        fn u(&mut self) -> u8;
    }
    struct A(u8);
    impl IR for A {
        fn u(&mut self) -> u8 {
            self.0 += 1;
            self.0
        }
    }
    struct Cfg(u8);
    impl Cfg {
        fn de(r: &mut dyn IR) -> Result<Cfg, ()> {
            let _ = r.u();
            Ok(Cfg(r.u()))
        }
    }
    trait RR<T> {
        fn rd(self, a: A) -> T;
    }
    impl<T, F: FnOnce(A) -> T> RR<T> for F {
        fn rd(self, a: A) -> T {
            self(a)
        }
    }
    struct P;
    impl P {
        fn go<T, F: RR<T>>(&self, f: F) -> Result<Option<T>, ()> {
            Ok(Some(f.rd(A(4))))
        }
    }
    pub fn main() {
        let r = P.go(|mut c| Cfg::de(&mut c)).unwrap();
        if let Some(x) = r {
            println!("{}", x.unwrap().0);
        }
    }
}

mod closure_gives_shared_object {
    trait IR {
        fn u(&mut self) -> u8;
    }
    struct A(u8);
    impl IR for A {
        fn u(&mut self) -> u8 {
            self.0 += 1;
            self.0
        }
    }
    struct Cfg(u8);
    impl Cfg {
        fn de(r: &mut dyn IR) -> Result<Cfg, ()> {
            let _ = r.u();
            Ok(Cfg(r.u()))
        }
    }
    trait RR<T> {
        fn rd(self, a: A) -> T;
    }
    impl<T, F: FnOnce(A) -> T> RR<T> for F {
        fn rd(self, a: A) -> T {
            self(a)
        }
    }
    fn de2(r: &dyn IS) -> Result<Cfg, ()> {
        Ok(Cfg(r.v()))
    }
    trait IS {
        fn v(&self) -> u8;
    }
    impl IS for A {
        fn v(&self) -> u8 {
            self.0
        }
    }
    struct P;
    impl P {
        fn go<T, F: RR<T>>(&self, f: F) -> Result<Option<T>, ()> {
            Ok(Some(f.rd(A(4))))
        }
    }
    pub fn main() {
        let r = P.go(|c| de2(&c)).unwrap();
        if let Some(x) = r {
            println!("{}", x.unwrap().0);
        }
    }
}

mod cast_to_open_rc {
    use std::{cell::RefCell, rc::Rc};
    struct K<T: ?Sized>(RefCell<T>);
    impl<T> From<T> for K<T> {
        fn from(v: T) -> Self {
            K(RefCell::from(v))
        }
    }
    struct P<T: ?Sized>(Rc<T>);
    type PM<T> = P<K<T>>;
    impl<T> From<T> for PM<T> {
        fn from(v: T) -> Self {
            P::from(K::from(v))
        }
    }
    impl<T> From<T> for P<T> {
        fn from(v: T) -> Self {
            P(v.into())
        }
    }
    impl<T: ?Sized> From<Box<T>> for P<T> {
        fn from(v: Box<T>) -> Self {
            P(v.into())
        }
    }
    impl<T: ?Sized> From<Rc<T>> for P<T> {
        fn from(v: Rc<T>) -> Self {
            P(v)
        }
    }
    trait I {
        fn n(&mut self) -> u8;
    }
    struct A(u8);
    impl I for A {
        fn n(&mut self) -> u8 {
            self.0 += 1;
            self.0
        }
    }
    struct W(PM<dyn I>);
    struct Z(P<dyn I>);
    fn mk(e: impl I + 'static) -> W {
        W(PM::from(Rc::from(K::from(e)) as Rc<K<_>>))
    }
    fn mz(e: impl I + 'static) -> Z {
        Z(P::from(Rc::new(e) as Rc<_>))
    }
    pub fn main() {
        println!("{}", mk(A(3)).0 .0 .0.borrow_mut().n());
        let mut z = mz(A(5));
        println!("{}", Rc::get_mut(&mut z.0 .0).unwrap().n());
    }
}

mod any_behind_reference {
    use std::{any::Any, marker::PhantomData, rc::Rc};
    pub trait Fac<R> {
        type Out;
        fn new(&self, r: R) -> Self::Out;
    }
    pub struct Map<F>(F);
    impl<R, O, F: Fn(R) -> O> Fac<R> for Map<F> {
        type Out = O;
        fn new(&self, r: R) -> O {
            (self.0)(r)
        }
    }
    pub trait IntoFac<S> {
        fn into_fac(self) -> S;
    }
    impl<F: Fn(u8) -> u8> IntoFac<Map<F>> for Map<F> {
        fn into_fac(self) -> Self {
            self
        }
    }
    pub struct Up<T>(PhantomData<T>);
    impl<T> Fac<T> for Up<T> {
        type Out = ();
        fn new(&self, _: T) {}
    }
    type Call<T> = dyn Fn(&T, &mut Vec<u8>);
    pub struct Builder<T, S, U = Up<T>> {
        up: Option<U>,
        on: Option<Rc<Call<T>>>,
        p: PhantomData<(T, S)>,
    }
    pub struct Service<T, S, U = Up<T>> {
        on: Option<Rc<Call<T>>>,
        s: S,
        p: PhantomData<(T, U)>,
    }
    impl<T, S: Fac<u8>> Service<T, S> {
        pub fn build() -> Builder<T, S> {
            Builder {
                up: None,
                on: None,
                p: PhantomData,
            }
        }
    }
    impl<T, S: Fac<u8>, U: Fac<T, Out = ()>> Builder<T, S, U> {
        pub fn keep(self, _: u8) -> Self {
            self
        }
        pub fn on_connect_ext<F: Fn(&T, &mut Vec<u8>) + 'static>(mut self, f: F) -> Self {
            self.on = Some(Rc::new(f));
            self
        }
        pub fn finish<F: IntoFac<S>>(self, f: F) -> Service<T, S, U> {
            let _ = self.up;
            Service {
                on: self.on,
                s: f.into_fac(),
                p: PhantomData,
            }
        }
    }
    impl<S: Fac<u8>, U: Fac<u32, Out = ()>> Service<u32, S, U> {
        pub fn tcp(self) -> Vec<u8> {
            let mut v = vec![];
            let _ = self.s.new(1);
            if let Some(f) = self.on {
                f(&7, &mut v);
            }
            v
        }
    }
    type Handler = Rc<dyn Fn(&dyn Any, &mut Vec<u8>)>;
    fn run(h: Option<Handler>, n: Option<u8>) -> Vec<u8> {
        let go = move || {
            let mut svc = Service::build().keep(1).keep(2);
            if let Some(n) = n {
                svc = svc.keep(n);
            }
            if let Some(h) = h.clone() {
                svc = svc.on_connect_ext(move |io: &_, ext: _| (h)(io as &dyn Any, ext));
            };
            svc.finish(Map(move |x: u8| x + 1)).tcp()
        };
        go()
    }
    pub fn main() {
        println!(
            "{:?} {:?}",
            run(Some(Rc::new(|a, v| v.push(a.downcast_ref::<u32>().copied().unwrap_or(0) as u8))), None),
            run(None, Some(1))
        );
    }
}

mod closure_takes_any {
    use std::{any::Any, rc::Rc};
    type H = Rc<dyn Fn(&dyn Any, &mut Vec<u8>)>;
    fn run(_: Option<H>) {}
    fn one(_: H) {}
    pub fn main() {
        run(Some(Rc::new(|a, v| v.push(a.downcast_ref::<u32>().copied().unwrap_or(0) as u8))));
    }
}

mod operators_of_many_types {
    use std::ops::{Div, Mul};
    pub trait Real {}
    impl Real for f32 {}
    pub trait Stimulus {}
    impl Stimulus for f32 {}
    pub trait FromScalar {
        type Scalar;
    }
    pub trait FromScalarArray<const N: usize>: FromScalar {
        fn from_array(s: [Self::Scalar; N]) -> Self;
    }
    impl FromScalar for f32 {
        type Scalar = f32;
    }
    pub trait Premultiply: Sized {
        type Scalar: Real + Stimulus;
        fn premultiply(self, a: Self::Scalar) -> PreAlpha<Self>;
    }
    pub struct PreAlpha<C: Premultiply> {
        pub color: C,
        pub alpha: C::Scalar,
    }
    pub unsafe trait ArrayCast {
        type Array;
    }
    unsafe impl<C, T, const N: usize> ArrayCast for PreAlpha<C>
    where
        C: Premultiply<Scalar = T> + ArrayCast<Array = [T; N]>,
    {
        type Array = [T; N];
    }
    pub struct Jab<T> {
        a: T,
        b: T,
    }
    unsafe impl<T> ArrayCast for Jab<T> {
        type Array = [T; 2];
    }
    impl<T> Premultiply for Jab<T>
    where
        T: Real + Stimulus + Clone + Mul<T, Output = T> + Div<T, Output = T>,
    {
        type Scalar = T;
        fn premultiply(self, a: T) -> PreAlpha<Self> {
            PreAlpha {
                color: Jab {
                    a: self.a * a.clone(),
                    b: self.b * a.clone(),
                },
                alpha: a,
            }
        }
    }
    impl<C: Premultiply, const N: usize> From<[C::Scalar; N]> for PreAlpha<C>
    where
        PreAlpha<C>: ArrayCast<Array = [C::Scalar; N]>,
    {
        fn from(_: [C::Scalar; N]) -> Self {
            panic!("array")
        }
    }
    impl<C> From<C> for PreAlpha<C>
    where
        C: Premultiply,
        C::Scalar: Stimulus,
    {
        fn from(_: C) -> Self {
            panic!("one")
        }
    }
    impl<T, V, const N: usize> From<[PreAlpha<Jab<T>>; N]> for PreAlpha<Jab<V>>
    where
        [T; N]: Default,
        V: FromScalarArray<N, Scalar = T>,
        Jab<T>: Premultiply<Scalar = T>,
        Jab<V>: Premultiply<Scalar = V>,
    {
        fn from(c: [PreAlpha<Jab<T>>; N]) -> Self {
            let (mut a, mut b, mut alpha): ([T; N], [T; N], [T; N]) = Default::default();
            for (i, c) in IntoIterator::into_iter(c).enumerate() {
                a[i] = c.color.a;
                b[i] = c.color.b;
                alpha[i] = c.alpha;
            }
            PreAlpha {
                color: Jab {
                    a: V::from_array(a),
                    b: V::from_array(b),
                },
                alpha: V::from_array(alpha),
            }
        }
    }
    pub fn main() {
        let p = Jab { a: 1f32, b: 2. }.premultiply(0.5);
        println!("{} {} {}", p.color.a, p.color.b, p.alpha);
    }
}

mod variable_of_first_reading {
    pub fn main() {
        let m = |v| {
            let r = v;
            r == "a"
        };
        println!("{}", m("a"));
    }
}

mod closures_twice {
    use std::ffi::{OsStr, OsString};
    struct M {
        vals: Vec<OsString>,
    }
    trait AnyArg<'a, 'b> {
        fn requires(&self) -> Option<&[(Option<&'b str>, &'a str)]>;
    }
    struct A;
    impl<'a, 'b> AnyArg<'a, 'b> for A
    where
        'static: 'b,
    {
        fn requires(&self) -> Option<&[(Option<&'b str>, &'a str)]> {
            None
        }
    }
    struct B<'a, 'b>(Vec<(Option<&'b str>, &'a str)>);
    impl<'a, 'b> AnyArg<'a, 'b> for B<'a, 'b> {
        fn requires(&self) -> Option<&[(Option<&'b str>, &'a str)]> {
            Some(&self.0)
        }
    }
    fn check<'a, 'b, T: AnyArg<'a, 'b>>(a: &T, ma: &M) -> bool {
        if let Some(reqs) = a.requires() {
            for &(val, name) in reqs.iter().filter(|&&(val, _)| val.is_some()) {
                let missing = |v| v == val.expect("internal") && !name.contains("x");
                if ma.vals.iter().any(missing) {
                    return true;
                }
            }
        }
        false
    }
    pub fn main() {
        let m = M { vals: vec!["a".into()] };
        let _: &OsStr = &m.vals[0];
        println!(
            "{} {} {}",
            check(&A, &m),
            check(&B(vec![(Some("a"), "n")]), &m),
            check(&B(vec![(Some("a"), "x")]), &m)
        );
    }
}

mod paths_and_bytes {
    fn paths(source: &[u8]) -> (Option<&[u8]>, bool, Option<&[u8]>) {
        let mut fields = source.split(|b| *b == 0);
        let mut installation = None;
        let mut is_system = false;
        let mut system = None;
        while let (Some(scope), Some(origin)) = (fields.next(), fields.next()) {
            let Some(path) = origin.strip_prefix(b"file:") else { continue };
            let first = installation.is_none();
            let ip = *installation.get_or_insert(path);
            if first {
                is_system = scope == b"system";
            }
            if scope == b"system" && system.is_none_or(|current| current == ip) {
                system = Some(path);
            }
        }
        (installation, is_system, system)
    }
    pub fn main() {
        println!("{:?}", paths(b"system\0file:a\0x\0file:b\0system\0file:c"));
    }
}

mod compared_references {
    //@ check-pass

    use std::cmp::Ordering;

    struct NotFloat;

    impl PartialEq<f64> for NotFloat {
        fn eq(&self, other: &f64) -> bool {
            other.is_nan()
        }
    }

    impl PartialEq<NotFloat> for f64 {
        fn eq(&self, other: &NotFloat) -> bool {
            other == self
        }
    }

    impl PartialOrd<f64> for NotFloat {
        fn partial_cmp(&self, other: &f64) -> Option<Ordering> {
            other.is_nan().then_some(Ordering::Equal)
        }
    }

    impl PartialOrd<NotFloat> for f64 {
        fn partial_cmp(&self, other: &NotFloat) -> Option<Ordering> {
            other.partial_cmp(self).map(Ordering::reverse)
        }
    }

    pub fn main() {
        let value = NotFloat;
        let _ = value == f64::NAN;
        let _ = value != f64::NAN;
        let _ = value < f64::NAN;
        let _ = value <= f64::NAN;
        let _ = value > f64::NAN;
        let _ = value >= f64::NAN;

        let _ = f64::NAN == value;
        let _ = f64::NAN != value;
        let _ = f64::NAN < value;
        let _ = f64::NAN <= value;
        let _ = f64::NAN > value;
        let _ = f64::NAN >= value;

        let _ = &value == &f64::NAN;
        let _ = &value != &f64::NAN;
        let _ = &value < &f64::NAN;
        let _ = &value <= &f64::NAN;
        let _ = &value > &f64::NAN;
        let _ = &value >= &f64::NAN;

        let _ = &f64::NAN == &value;
        let _ = &f64::NAN != &value;
        let _ = &f64::NAN < &value;
        let _ = &f64::NAN <= &value;
        let _ = &f64::NAN > &value;
        let _ = &f64::NAN >= &value;

        generic(value);
    }

    fn generic<T: PartialOrd<f64>>(value: T) {
        let _ = value == f64::NAN;
        let _ = value != f64::NAN;
        let _ = value < f64::NAN;
        let _ = value <= f64::NAN;
        let _ = value > f64::NAN;
        let _ = value >= f64::NAN;
    }
}

fn main() {
    print!("chain_of_slices: ");
    chain_of_slices::main();
    print!("casts_to_wide: ");
    casts_to_wide::main();
    print!("borrow_of_array: ");
    borrow_of_array::main();
    print!("loop_item_later: ");
    loop_item_later::main();
    print!("shared_self: ");
    shared_self::main();
    print!("loop_in_closure: ");
    loop_in_closure::main();
    print!("ordering_of_refs: ");
    ordering_of_refs::main();
    print!("key_told_later: ");
    key_told_later::main();
    print!("loop_over_opaque: ");
    loop_over_opaque::main();
    print!("tuple_in_closure: ");
    tuple_in_closure::main();
    print!("equal_references: ");
    equal_references::main();
    print!("closure_gives_object: ");
    closure_gives_object::main();
    print!("closure_gives_shared_object: ");
    closure_gives_shared_object::main();
    print!("cast_to_open_rc: ");
    cast_to_open_rc::main();
    print!("any_behind_reference: ");
    any_behind_reference::main();
    print!("closure_takes_any: ");
    closure_takes_any::main();
    print!("operators_of_many_types: ");
    operators_of_many_types::main();
    print!("variable_of_first_reading: ");
    variable_of_first_reading::main();
    print!("closures_twice: ");
    closures_twice::main();
    print!("paths_and_bytes: ");
    paths_and_bytes::main();
    print!("compared_references: ");
    compared_references::main();
}
