use regex_automata::{meta::Regex, dfa::regex::Regex as D, util::captures::Captures};
fn main() {
    let text = "Sherlock Holmes, 221b Baker Street; tel 020-7224-3688, x@y.org, 2026-12-29 and foo.bar@example.com";
    for p in [r"\d+", r"[A-Z][a-z]+", r"(\d{4})-(\d{2})-(\d{2})", r"[\w.]+@[\w.]+", r"Holmes|Baker", r"(?i)SHER", r"\bfoo\b", r"a*?", r"[^\x00-\x7F]", r"(a|b|ab)*c"] {
        let r = Regex::new(p).unwrap(); println!("{p} {:?} {}", r.find_iter(text).take(12).map(|m| m.range()).collect::<Vec<_>>(), r.is_match(text)); let mut c: Captures = r.create_captures(); r.captures(text, &mut c); println!("  {:?}", c.iter().map(|g| g.map(|g| (g.start, g.end))).collect::<Vec<_>>());
    }
    println!("{:?}", Regex::new("(").is_err()); let d = D::new(r"[0-9]{3}-[0-9]{4}").unwrap(); println!("{:?}", d.find_iter(text).collect::<Vec<_>>()); let r = Regex::new_many(&["foo", "Str", r"\d\d\d"]).unwrap(); println!("{:?}", r.find_iter(text).map(|m| (m.pattern().as_usize(), m.start())).collect::<Vec<_>>());
}
