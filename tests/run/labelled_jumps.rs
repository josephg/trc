// `continue` and `break` to every label around, from every place in all nestings of three loops, with and without values to drop on the way.
use std::cell::Cell;
extern "C" { fn putchar(c: i32) -> i32; }
struct T { h: Cell<u32>, r: Cell<u32>, fuel: Cell<u32> }
impl T {
    fn hit(&self, x: u32) { self.h.set((self.h.get() ^ x).wrapping_mul(16777619).rotate_left(5)); }
    /// Which way to go. In the end always straight on, so that every loop ends.
    fn way(&self) -> u32 {
        if self.fuel.get() == 0 { return 99; }
        self.fuel.set(self.fuel.get() - 1);
        self.r.set(self.r.get().wrapping_mul(1103515245).wrapping_add(12345));
        (self.r.get() >> 16) % 10
    }
}
struct D<'a>(&'a T, u32);
impl Drop for D<'_> { fn drop(&mut self) { self.0.hit(self.1); } }
macro_rules! lp {
    (F $l:lifetime $t:ident $n:literal $b:block) => { $l: for i in 0..3u32 { $t.hit(i + $n); $b } };
    (W $l:lifetime $t:ident $n:literal $b:block) => { let mut i = 0; $l: while i < 3 { i += 1; $t.hit(i + $n); $b } };
    (L $l:lifetime $t:ident $n:literal $b:block) => { let mut i = 0; $l: loop { if i == 3 { break; } i += 1; $t.hit(i + $n); $b } };
    // Without a jump back of its own.
    (O $l:lifetime $t:ident $n:literal $b:block) => { $l: loop { $t.hit($n); $b break; } };
}
macro_rules! keep { (d $t:ident $n:literal) => { D($t, $n) }; (n $t:ident $n:literal) => { () } }
macro_rules! nest { ($($f:ident $x:ident $y:ident $z:ident)*) => { $(
    #[inline(never)] fn $f(t: &T) -> u32 { go!(n t $x $y $z); 1 }
    mod $f { use super::*; #[inline(never)] pub fn d(t: &T) -> u32 { go!(d t $x $y $z); 2 } }
)*
    fn all(t: &T) { $( t.fuel.set(40); let a = $f(t); t.hit(a); t.fuel.set(40); let b = $f::d(t); t.hit(b); )* }
} }
macro_rules! go { ($d:ident $t:ident $x:ident $y:ident $z:ident) => {
    lp!($x 'a $t 10 {
        let _p = keep!($d $t 101);
        match $t.way() { 0 => continue 'a, 1 => break 'a, _ => {} }
        lp!($y 'b $t 20 {
            let _q = keep!($d $t 102);
            match $t.way() { 0 => continue 'a, 1 => break 'a, 2 => continue 'b, 3 => break 'b, _ => {} }
            lp!($z 'c $t 30 {
                let _r = keep!($d $t 103);
                match $t.way() { 0 => continue 'a, 1 => break 'a, 2 => continue 'b, 3 => break 'b, 4 => continue 'c, 5 => break 'c, 6 => return 7, _ => {} }
                $t.hit(40);
            });
            if $t.way() == 0 { continue 'a; }
            $t.hit(50);
        });
        $t.hit(60);
    });
} }
nest! {
    fff F F F  ffw F F W  ffl F F L  ffo F F O  fwf F W F  fww F W W  fwl F W L  fwo F W O  flf F L F  flw F L W  fll F L L  flo F L O  fof F O F  fow F O W  fol F O L  foo F O O
    wff W F F  wfw W F W  wfl W F L  wfo W F O  wwf W W F  www W W W  wwl W W L  wwo W W O  wlf W L F  wlw W L W  wll W L L  wlo W L O  wof W O F  wow W O W  wol W O L  woo W O O
    lff L F F  lfw L F W  lfl L F L  lfo L F O  lwf L W F  lww L W W  lwl L W L  lwo L W O  llf L L F  llw L L W  lll L L L  llo L L O  lof L O F  low L O W  lol L O L  loo L O O
    off O F F  ofw O F W  ofl O F L  ofo O F O  owf O W F  oww O W W  owl O W L  owo O W O  olf O L F  olw O L W  oll O L L  olo O L O  oof O O F  oow O O W  ool O O L  ooo O O O
}
/// Only the jump out of the inner loop goes back.
fn search(n: usize) -> usize { let mut p = 0; let mut c = 0; 'a: loop { c += 1; for i in 0..n { if i + p == 7 { p += 3; continue 'a; } } return p * 100 + c; } }
fn print(x: u32) { for i in 0..8 { let d = x >> (28 - 4 * i) & 15; unsafe { putchar((if d < 10 { 48 + d } else { 87 + d }) as i32); } } unsafe { putchar(10); } }
fn main() {
    let t = T { h: Cell::new(2166136261), r: Cell::new(1), fuel: Cell::new(0) };
    for _ in 0..20 { all(&t); print(t.h.get()); }
    print(search(5) as u32); print(search(9) as u32);
}
