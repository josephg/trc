#[derive(Debug, PartialEq, Clone)] enum Er<F, E = F> { Error(E), Failure(F) }
fn f<E: Default>(i: u8) -> Result<u8, Er<E>> { if i == 1 { Ok(1) } else { Err(Er::Error(E::default())) } }
fn g<E: Default>(i: u8) -> Er<E> { Er::Error(E::default()) }
fn main() {
    assert!(g(1) == Er::Error(0u8));
    assert!(f(3) == Err(Er::Error(0u8)));
    assert_eq!(g(3), Er::Error((0u8, false)));
    println!("told by the other side");
}
