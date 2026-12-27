// One reference may be called in a constant, more may not.
const ONE: Result<u8, bool> = (&Err)(false);
const THREE: Result<u8, bool> = (&&&Err)(false); //~ ERROR cannot call conditionally-const closure in constants

fn main() {}
