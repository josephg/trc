struct Held<T = impl Copy>(T); //~ ERROR
type Outcome<T, E = impl std::error::Error> = Result<T, E>; //~ ERROR
fn held() -> Held {
    Held(0)
}
fn main() -> Outcome<()> {
    held();
    Ok(())
}
