trait Tr<'a> {}
trait X where Self: Tr<'a> {} fn main() {}
