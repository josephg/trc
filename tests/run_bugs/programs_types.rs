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

mod opaque_iterators {
    enum Term<S> {
        Str(S),
        Arr(Option<Box<Term<S>>>),
        Two(Box<Term<S>>, Box<Term<S>>),
        No,
    }
    impl<S> Term<S> {
        fn as_str(&self) -> Option<&S> {
            if let Term::Str(s) = self {
                Some(s)
            } else {
                None
            }
        }
        fn unconcat(&self) -> Box<dyn Iterator<Item = &Self> + '_> {
            match self {
                Term::Two(a, b) => Box::new(a.unconcat().chain(b.unconcat())),
                _ => Box::new(core::iter::once(self)),
            }
        }
    }
    struct Im<'a> {
        meta: &'a Option<Term<&'a str>>,
    }
    impl<'a> Im<'a> {
        fn paths(&self) -> impl Iterator<Item = String> + '_ {
            let p = self.meta.as_ref().and_then(|v| {
                let iter = if let Term::Arr(Some(a)) = v {
                    Box::new(a.unconcat().filter_map(|v| v.as_str()))
                } else if let Some(s) = v.as_str() {
                    Box::new(core::iter::once(s))
                } else {
                    Box::new(core::iter::empty()) as Box<dyn Iterator<Item = _>>
                };
                Some(iter.map(|s| s.to_string()))
            });
            p.into_iter().flatten()
        }
    }
    pub fn main() {
        for t in [
            Some(Term::Str("a")),
            None,
            Some(Term::No),
            Some(Term::Arr(Some(Box::new(Term::Two(Box::new(Term::Str("x")), Box::new(Term::Str("y"))))))),
        ] {
            println!("{:?}", Im { meta: &t }.paths().collect::<Vec<_>>());
        }
    }
}

mod callable_as_constructor {
    trait Function<A, K>: Send + Sync + 'static {
        type Return;
        fn call(&self, n: u8) -> u8;
    }
    struct Plain;
    struct Asy;
    trait Un: Sized {
        fn un(n: u8) -> Self;
    }
    impl Un for u8 {
        fn un(n: u8) -> u8 {
            n
        }
    }
    #[derive(Debug, Clone)]
    struct Value(u8);
    impl Un for Value {
        fn un(n: u8) -> Self {
            Value(n)
        }
    }
    trait Ret {
        fn r(self) -> u8;
    }
    trait ToV {
        fn v(self) -> u8;
    }
    impl ToV for u8 {
        fn v(self) -> u8 {
            self
        }
    }
    impl ToV for Value {
        fn v(self) -> u8 {
            self.0
        }
    }
    impl<T: ToV> ToV for Option<T> {
        fn v(self) -> u8 {
            self.map_or(0, |x| x.v())
        }
    }
    impl<T: ToV, E: ToV> ToV for Result<T, E> {
        fn v(self) -> u8 {
            match self {
                Ok(x) => x.v(),
                Err(x) => x.v(),
            }
        }
    }
    impl<T: ToV> Ret for T {
        fn r(self) -> u8 {
            self.v()
        }
    }
    impl<T, U> Function<(), Plain> for T
    where
        T: 'static + Send + Sync + Fn() -> U,
        U: Ret,
    {
        type Return = U;
        fn call(&self, _: u8) -> u8 {
            self().r()
        }
    }
    impl<T, U, A> Function<(A,), Plain> for T
    where
        T: 'static + Send + Sync + Fn(A) -> U,
        U: Ret,
        A: Un,
    {
        type Return = U;
        fn call(&self, n: u8) -> u8 {
            self(A::un(n)).r()
        }
    }
    impl<T, U, A, B> Function<(A, B), Plain> for T
    where
        T: 'static + Send + Sync + Fn(A, B) -> U,
        U: Ret,
        A: Un,
        B: Un,
    {
        type Return = U;
        fn call(&self, n: u8) -> u8 {
            self(A::un(n), B::un(n)).r()
        }
    }
    struct Ref<T: ?Sized>(std::marker::PhantomData<T>);
    struct Mut<T: ?Sized>(std::marker::PhantomData<T>);
    trait UnRef {
        fn unr<'a>(n: u8) -> &'a Self;
        fn unm<'a>(n: u8) -> &'a mut Self;
    }
    impl UnRef for u8 {
        fn unr<'a>(n: u8) -> &'a u8 {
            Box::leak(Box::new(n))
        }
        fn unm<'a>(n: u8) -> &'a mut u8 {
            Box::leak(Box::new(n))
        }
    }
    impl UnRef for str {
        fn unr<'a>(_: u8) -> &'a str {
            "x"
        }
        fn unm<'a>(_: u8) -> &'a mut str {
            panic!()
        }
    }
    impl<T, U, A> Function<(Ref<A>,), Plain> for T
    where
        T: 'static + Send + Sync + Fn(&A) -> U,
        U: Ret,
        A: ?Sized + UnRef,
    {
        type Return = U;
        fn call(&self, n: u8) -> u8 {
            self(A::unr(n)).r()
        }
    }
    impl<T, U, A> Function<(Mut<A>,), Plain> for T
    where
        T: 'static + Send + Sync + Fn(&mut A) -> U,
        U: Ret,
        A: ?Sized + UnRef,
    {
        type Return = U;
        fn call(&self, n: u8) -> u8 {
            self(A::unm(n)).r()
        }
    }
    impl<T, U, A> Function<(A,), Asy> for T
    where
        T: 'static + Send + Sync + Fn(A) -> U,
        U: std::future::Future,
        A: Un,
    {
        type Return = U;
        fn call(&self, _: u8) -> u8 {
            0
        }
    }
    struct M<T>(Vec<u8>, std::marker::PhantomData<T>);
    impl<T> M<T> {
        fn ctor<F, A>(&mut self, f: F) -> Result<&mut Self, String>
        where
            F: Function<A, Plain, Return = T>,
        {
            self.0.push(f.call(3));
            Ok(self)
        }
    }
    pub fn main() -> Result<(), String> {
        let mut m = M::<Option<Value>>(vec![], std::marker::PhantomData);
        m.ctor(Option::Some)?.ctor(Option::Some)?;
        println!("{:?}", m.0);
        let mut m = M::<Result<Value, Value>>(vec![], std::marker::PhantomData);
        m.ctor(Result::Ok)?;
        println!("{:?}", m.0);
        Ok(())
    }
}

mod method_of_primitive_by_module {
    use core::str;
    fn f(p: &str, mut count: usize) -> Option<usize> {
        let precision = p;
        if precision == "*" {
            count += 1;
            Some(count)
        } else if !precision.is_empty() {
            str::parse::<usize>(precision).ok()
        } else {
            None
        }
    }
    pub fn main() {
        println!("{:?} {:?} {:?}", f("*", 1), f("12", 1), f("", 1));
    }
    fn g() {
        let _ = str::from_utf8(&[65]);
    }
}

mod closure_of_references {
    struct Ctxt<'a, 'hir, 'arena> {
        q: &'a mut Vec<u8>,
        h: &'hir u8,
        s: &'arena u8,
    }
    trait Needs<'a, 'hir> {
        fn assign(&mut self, cx: &mut Ctxt<'a, 'hir, '_>, a: u8) -> Result<(), u8>;
    }
    struct N(u8);
    impl<'a, 'hir> Needs<'a, 'hir> for N {
        fn assign(&mut self, cx: &mut Ctxt<'a, 'hir, '_>, a: u8) -> Result<(), u8> {
            cx.q.push(a + *cx.h + *cx.s);
            self.0 += a;
            Ok(())
        }
    }
    fn go<'a, 'hir>(
        cx: &mut Ctxt<'a, 'hir, '_>,
        addr: u8,
        load: &mut dyn FnMut(&mut Ctxt<'a, 'hir, '_>, &mut dyn Needs<'a, 'hir>) -> Result<u8, u8>,
    ) -> Result<u8, u8> {
        load(cx, &mut N(addr))
    }
    fn run<'a, 'hir>(cx: &mut Ctxt<'a, 'hir, '_>, addr: u8) -> Result<u8, u8> {
        let mut load = |cx: &mut Ctxt<'a, 'hir, '_>, needs: &mut dyn Needs<'a, 'hir>| {
            needs.assign(cx, addr)?;
            Ok(7)
        };
        go(cx, addr, &mut load)
    }
    pub fn main() {
        let mut v = vec![];
        println!("{:?}", run(&mut Ctxt { q: &mut v, h: &1, s: &2 }, 5));
        println!("{v:?}");
    }
}

mod name_of_struct_and_fn {
    // A struct, a fn and a const may share their names.
    #[derive(Clone, Debug)]
    pub struct Conv<T> {
        pub arg: T,
    }
    #[allow(non_snake_case)]
    pub const fn Conv<T>(arg: T) -> Conv<T> {
        Conv { arg }
    }
    impl Conv<u8> {
        const fn conv(self) -> u8 {
            self.arg
        }
    }
    impl Conv<u16> {
        const fn conv(self) -> u8 {
            self.arg as u8 + 1
        }
    }
    pub struct Splice<T> {
        pub arg: T,
    }
    impl Splice<u16> {
        const fn conv(self) -> u8 {
            Conv { arg: self.arg }.conv()
        }
    }
    #[derive(Debug)]
    struct Both {
        n: u8,
    }
    #[allow(non_upper_case_globals)]
    const Both: u8 = 7;
    impl Both {
        fn twice(&self) -> u8 {
            self.n * 2
        }
    }
    fn f(b: u8) -> u8 {
        Conv { arg: b }.conv() + Both { n: b }.twice() + Both
    }
    fn kept() -> &'static Conv<u8> {
        &Conv { arg: 3 }
    }
    pub fn main() {
        println!("{} {} {:?}", Splice { arg: 4u16 }.conv(), f(5), kept());
        let g = Conv::<u8>;
        println!("{:?} {:?}", g(1), &Conv { arg: "x" }.clone());
    }
}

mod negative_arguments {
    // Negative constants as generic arguments in signatures.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Within<const LOW: i32, const HIGH: i32>(i32);
    struct Tagged<const N: i8, T>(T);
    impl<const LOW: i32, const HIGH: i32> Within<LOW, HIGH> {
        fn wider<const A: i32, const B: i32>(self) -> Within<A, B> {
            const {
                assert!(A <= LOW && HIGH <= B);
            }
            Within(self.0)
        }
    }
    fn wide(a: Within<-9, 9>) -> Within<-100, 100> {
        a.wider()
    }
    fn narrow(a: Within<-100, { -7 }>) -> Option<Within<0, -5>> {
        Some(Within(a.0))
    }
    fn tagged(t: Tagged<-1, u8>) -> impl Fn(Within<-1, 1>) -> i32 {
        move |w| w.0 + t.0 as i32
    }
    fn only() -> [Tagged<-128, ()>; 2] {
        [Tagged(()), Tagged(())]
    }
    pub fn main() {
        println!("{:?} {:?} {}", wide(Within(4)), narrow(Within(-20)), only().len());
        println!("{}", tagged(Tagged(3))(Within(-1)));
    }
}

mod import_named_as_parameter {
    // A macro imported in a block has the name of a parameter.
    mod lib {
        macro_rules! time_now {
            ($($t:tt)*) => {
                1u32
            };
        }
        pub(crate) use time_now as time;
        pub fn date() -> u32 {
            5
        }
    }
    fn set<T: Into<Option<u32>>>(time: T) -> Option<u32> {
        use lib::{date, time};
        static MAX: u32 = time!(23:59);
        time.into().map(|time| std::cmp::min(time, MAX) + date())
    }
    pub fn main() {
        println!("{:?} {:?}", set(3), set(None));
    }
}

mod module_in_constant {
    // As bitflags: a module in a block has constants with the names of types around it, which it also gets by a glob.
    mod gen {
        #[derive(Clone, Copy, Debug)]
        pub enum Range {
            Automatic,
            Full,
        }
        pub struct Capability(pub u32);
        pub trait Flags {
            const NAMES: &'static [&'static str];
        }
        impl Flags for Capability {
            const NAMES: &'static [&'static str] = {
                mod names {
                    #[allow(unused_imports)]
                    use super::*;
                    pub(super) const Range: &str = "Range";
                    pub(super) const Other: &str = "Other";
                }
                &[names::Range, names::Other]
            };
        }
        pub fn all() -> [&'static str; 2] {
            mod names {
                use super::*;
                pub(super) const Range: &str = "R";
                pub(super) const Full: &str = "F";
                pub(super) fn all() -> Option<Range> {
                    None
                }
            }
            let _ = names::all();
            if "F" == names::Full {
                println!("not a struct");
            }
            if "R" == names::Range {
                println!("nor this");
            }
            [names::Range, names::Full]
        }
    }
    use gen::Flags;
    pub fn main() {
        println!("{:?} {:?} {:?}", gen::Capability::NAMES, gen::all(), gen::Range::Full);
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
    print!("opaque_iterators: ");
    opaque_iterators::main();
    print!("callable_as_constructor: ");
    callable_as_constructor::main();
    print!("method_of_primitive_by_module: ");
    method_of_primitive_by_module::main();
    print!("closure_of_references: ");
    closure_of_references::main();
    print!("name_of_struct_and_fn: ");
    name_of_struct_and_fn::main();
    print!("negative_arguments: ");
    negative_arguments::main();
    print!("import_named_as_parameter: ");
    import_named_as_parameter::main();
    print!("module_in_constant: ");
    module_in_constant::main();
}
