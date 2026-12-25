// The body of an arm may be a block with a `?` behind it.
use std::{fmt::Debug, sync::Arc};

fn one(n: u8) -> Result<Arc<dyn Debug>, String> {
    let a: Arc<dyn Debug> = match n {
        0 => Arc::new(1),
        1 => { Ok::<_, String>(Arc::new("two")) }?,
        x => { Err(format!("bad {x}")) }?,
    };
    Ok(a)
}

fn two(n: u8) -> Result<Option<u8>, String> {
    let a = match n {
        0 => None,
        1 => match n { _ => Err("one".to_string()) }?,
        _ => unsafe { Ok::<_, String>(Some(*&raw const n)) }?,
    };
    Ok(a)
}

fn main() { for n in 0..3 { println!("{:?} {:?}", one(n), two(n)); } }
