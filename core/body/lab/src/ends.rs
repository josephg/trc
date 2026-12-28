//! Does the reader come to an end? With wrong types, as those of `small/within.rs`, and with types that are small to
//! write and large to look through.

use crate::forms::{add_body, functions};
use crate::world::World;
use derust_body::code::Verdict;
use derust_body::door::Door;
use derust_body::Worker;
use std::sync::mpsc::channel;
use std::time::Duration;

/// `let a1 = (a0, a0); let a2 = (a1, a1);`: 2^`steps` parts, all of the same few types.
fn doubled(first: &str, steps: usize) -> String {
    let lines: String = (1..=steps).map(|i| format!("let a{i} = (a{0}, a{0});\n", i - 1)).collect();
    format!("{{ let a0 = {first};\n{lines} let r = &a{steps}; }}")
}

/// `false`: one body has taken longer than `limit` seconds; or one with a type within itself was not refused.
pub fn all_end(mut world: World, text: &str, limit: u64) -> bool {
    let model = world.bodies().find(|body| world.name_of(*body).ends_with("::names::all"));
    let scope = world.body(model.expect("the function that uses all names")).scope;
    let (mut texts, _) = functions(&mut world, text).expect("the file can be cut into tokens");
    let wrong = texts.len();
    // rustc takes twice as long for each further line; we need not. With a number of an open type we still do.
    texts.extend([doubled("1u8", 60), doubled("NAME", 60)]);
    let bodies: Vec<_> = texts
        .iter()
        .map(|text| add_body(&mut world, text, scope).expect("it can be cut into tokens"))
        .collect();
    let (says, hears) = channel();
    // One that does not end is left behind; the process ends without it.
    let reader = std::thread::Builder::new().stack_size(8 << 20).spawn(move || {
        let mut worker = Worker::new(&world);
        for body in bodies {
            let said = match worker.check(body, None).verdict {
                Verdict::Code(_) => "code".to_string(),
                verdict => format!("{verdict:?}"),
            };
            if says.send(said).is_err() {
                return;
            }
        }
    });
    drop(reader.expect("a thread"));
    let mut good = true;
    for (i, text) in texts.iter().enumerate() {
        let start: String = text.chars().take(200).collect();
        let Ok(said) = hears.recv_timeout(Duration::from_secs(limit)) else {
            println!("NO END after {limit} s, or a crash: {start}");
            return false;
        };
        // What rustc takes is read, and of the others none gives code.
        if (said == "code") != (i >= wrong) {
            println!("{said}: {start}");
            good = false
        }
    }
    println!("{} functions have come to an end", texts.len());
    good && wrong > 0
}
