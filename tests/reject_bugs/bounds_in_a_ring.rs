// Each impl holds if the next one does, and the last one if the first does. About 0.02 s; it took 10 s.
trait T { type A; const N: u32 = 1; }
trait U {}
impl U for () {}
struct X0; impl T for X0 where <X1 as T>::A: U, <X1 as T>::A: Copy, X1: T { type A = (); } //~ ERROR overflow evaluating the requirement
struct X1; impl T for X1 where <X2 as T>::A: U, <X2 as T>::A: Copy, X2: T { type A = (); }
struct X2; impl T for X2 where <X3 as T>::A: U, <X3 as T>::A: Copy, X3: T { type A = (); }
struct X3; impl T for X3 where <X4 as T>::A: U, <X4 as T>::A: Copy, X4: T { type A = (); }
struct X4; impl T for X4 where <X5 as T>::A: U, <X5 as T>::A: Copy, X5: T { type A = (); }
struct X5; impl T for X5 where <X6 as T>::A: U, <X6 as T>::A: Copy, X6: T { type A = (); }
struct X6; impl T for X6 where <X0 as T>::A: U { type A = (); }
fn need<K: T>(_: K) -> u32 { K::N } fn main() { println!("{}", need(X0)); }
