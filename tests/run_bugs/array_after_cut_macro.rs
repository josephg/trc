// An array keeps its first element, whatever a `cfg` cut out before in what a macro made: `[macro!()]` in the fn read
// before remembered a place, where the next fn has the start of something that is cut out.
macro_rules! five {
    () => {
        5u8
    };
}

macro_rules! cut {
    ($x:expr) => {
        #[cfg(any())]
        {
            $x
        }
    };
}

#[inline(never)]
fn one_element() -> usize {
    let list = [five!()];
    list.len()
}

#[inline(never)]
fn after_if(s: &[u8]) -> usize {
    if s.len() == 9 {
        cut!(1)
    }
    let list: &[u8] = &[s[0], 2, 3];
    list.len()
}

#[inline(never)]
fn one_element_again() -> usize {
    let list = [five!()];
    list.len()
}

#[inline(never)]
fn after_closure(s: &[u8]) -> usize {
    let _nothing = || {
        cut!(1)
    };
    let list: &[u8] = &[s[0], 2, 3];
    list.len()
}

#[inline(never)]
fn one_element_more() -> usize {
    let list = [five!()];
    list.len()
}

#[inline(never)]
fn repeated(s: &[u8]) -> usize {
    if s.len() == 9 {
        cut!(1)
    }
    let list = [s[0]; 4];
    list.len()
}

fn main() {
    println!("{} {}", one_element(), after_if(&[1]));
    println!("{} {}", one_element_again(), after_closure(&[1]));
    println!("{} {}", one_element_more(), repeated(&[1]));
}
