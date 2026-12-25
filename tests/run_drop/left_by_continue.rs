// What is made for one statement ends where `continue` or `break` leaves the loop, too: its drop is not one of the next round.
use std::sync::{Arc, Mutex};
type Check<'a, T> = Arc<Mutex<dyn FnMut(&T) -> Option<String> + 'a>>;
struct Input<'a, T> { default: Option<T>, check: Option<Check<'a, T>>, said: Vec<String> }

impl<T: Clone + std::str::FromStr> Input<'_, T> {
    fn say(&mut self, s: &str) -> Result<(), String> { self.said.push(s.to_string()); if self.said.len() > 9 { Err("too much".into()) } else { Ok(()) } }
    fn ask(mut self, mut lines: Vec<&str>) -> Result<(T, Vec<String>), String> {
        let mut said = vec![];
        loop {
            let line = lines.pop().ok_or("the end")?;
            if line.is_empty() {
                if let Some(ref default) = self.default {
                    if let Some(ref mut check) = self.check {
                        if let Some(e) = check.lock().unwrap()(default) { said.push(e); continue; }
                    }
                }
            }
            match line.parse::<T>() {
                Ok(value) => {
                    if let Some(ref mut check) = self.check {
                        if let Some(e) = check.lock().unwrap()(&value) { tell(&mut said, &e)?; continue; }
                    }
                    self.say(line)?;
                    said.append(&mut self.said);
                    return Ok((value, said));
                }
                Err(_) => { tell(&mut said, "no number")?; continue; }
            }
        }
    }
}
fn tell(l: &mut Vec<String>, s: &str) -> Result<(), String> { l.push(s.to_string()); Ok(()) }

fn main() {
    let mut calls = 0;
    let check: Check<u32> = Arc::new(Mutex::new(|x: &u32| { calls += 1; (*x < 5).then(|| format!("{x} is small")) }));
    let r = Input { default: Some(1), check: Some(check), said: vec![] }.ask(vec!["9", "7", "3", "x", ""]).unwrap();
    assert_eq!(r, (7, ["1 is small", "no number", "3 is small", "7"].map(String::from).to_vec()));
    assert_eq!(calls, 3);
}
