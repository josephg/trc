//! Ways out of a body or a loop that end alike. Each `?`, `return` and `break` drops all that is due then, so without
//! this the code of a fn grows with the square of its size. Once `elab` has said what is left at each `DROP`, an
//! earlier way out jumps into the last one that it ends like: always forward, so nothing has to live longer for it, and
//! there is no flag that was not there before. With many values due even writing these drops takes too long. A `return`
//! or `?` jumps to a chain of drops then, which `far_ends` writes behind the body: from the last value to the first
//! one, and each way out comes in where it belongs. If such a value was moved on some ways only, it gets a flag.
use super::drops::{Own, Sch};
use super::*;

