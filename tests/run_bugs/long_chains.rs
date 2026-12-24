// Each step of a chain of iterators or parsers asks twice for the one before.
trait Parser { type Input: Iterator; type Output; fn parse(self, i: Self::Input) -> Result<(Self::Output, Self::Input), ()>; fn chain<P>(self, p: P) -> Chain<Self, P> where Self: Sized { Chain(self, p) } }
struct Token<T: Iterator>(T::Item);
impl<T: Iterator> Parser for Token<T> where T::Item: PartialEq { type Input = T; type Output = T::Item; fn parse(self, mut i: T) -> Result<(T::Item, T), ()> { if i.next().ok_or(())? == self.0 { Ok((self.0, i)) } else { Err(()) } } }
struct Chain<L, R>(L, R);
impl<L: Parser, R: Parser<Input = L::Input>> Parser for Chain<L, R> { type Input = L::Input; type Output = (L::Output, R::Output); fn parse(self, i: L::Input) -> Result<(Self::Output, L::Input), ()> { let (a, i) = self.0.parse(i)?; let (b, i) = self.1.parse(i)?; Ok(((a, b), i)) } }
fn test<I: Iterator<Item = i32>>(i: I) -> Result<((), I), ()> {
    Chain(Token(0), Token(1)).chain(Chain(Token(2), Token(3))).chain(Chain(Token(4), Token(5))).chain(Chain(Token(6), Token(7))).chain(Chain(Token(8), Token(9)))
        .chain(Chain(Token(10), Token(11))).chain(Chain(Token(12), Token(13))).chain(Chain(Token(14), Token(15))).chain(Chain(Token(16), Token(17))).parse(i).map(|(_, i)| ((), i))
}
fn main() {
    println!("{:?}", test(0..20).map(|(_, i)| i));
    println!("{:?}", test(1..20).is_err());
    let c = 2; let bv = vec![2]; let b = bv.iter().filter(|a| **a == c);
    let r = vec![1, 2, 3].into_iter()
        .filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a))
        .filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a)).filter(|a| b.clone().any(|b| *b == *a))
        .map(|x| x + 1).filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1).filter(|a| *a != 0).skip(0).take(9).filter(|a| *a != 0)
        .map(|x| x * 2).filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1).filter(|a| *a != 0).skip(0).take(9).filter(|a| *a != 0)
        .collect::<Vec<_>>();
    println!("{r:?}");
}
