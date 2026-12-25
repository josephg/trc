// Each of `Num` and `Native` names the other in an associated type, so their bounds tell of ever new types.
trait Div: Sized {
    type Out;
    fn div(self) -> Self::Out;
}
trait Native: Div<Out = <Self::Ty as Num>::Native> + Copy + Into<f64> {
    type Ty: Num;
    type Own: Num<Native = Self>;
}
trait Kind {
    type P;
    type Arr: Clone + Default;
}
trait Num: Kind<P = Self::Native, Arr = Vec<Self::Native>> {
    type Native: Native;
}
impl Div for u8 {
    type Out = f64;
    fn div(self) -> f64 {
        self as f64 / 2.0
    }
}
impl Div for f64 {
    type Out = f64;
    fn div(self) -> f64 {
        self / 2.0
    }
}
struct U;
struct F;
impl Kind for U {
    type P = u8;
    type Arr = Vec<u8>;
}
impl Kind for F {
    type P = f64;
    type Arr = Vec<f64>;
}
impl Num for U {
    type Native = u8;
}
impl Num for F {
    type Native = f64;
}
impl Native for u8 {
    type Ty = F;
    type Own = U;
}
impl Native for f64 {
    type Ty = F;
    type Own = F;
}
struct Ca<T: Num>(Vec<T::Native>);
trait Apply<T> {
    fn halves(&self) -> Vec<f64>;
}
impl<T: Num> Apply<T::Native> for Ca<T> {
    fn halves(&self) -> Vec<f64> {
        self.0.iter().map(|x| x.div().div().div().into()).collect()
    }
}
fn main() {
    println!("{:?} {:?}", Ca::<U>(vec![8, 16]).halves(), Ca::<F>(vec![4.0]).halves());
}
