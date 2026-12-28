//! Which crates there are.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Plan {
    pub crates: Vec<PlanCrate>,
}
/// `deps`: the name by which it is known, and the crate, or nothing if that is not part of the project.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct PlanCrate {
    pub name: String,
    pub root: String,
    pub deps: Vec<(String, Option<String>)>,
    pub cfg: Vec<(String, Option<String>)>,
}
impl Plan {
    /// `crate NAME ROOT [dep | dep=crate]..` and `cfg NAME [key | key="value"]..`; below what is used stands what uses
    /// it.
    pub fn read(t: &str) -> Plan {
        let mut p = Plan::default();
        for l in t.lines() {
            let mut w = l.split_whitespace();
            match (w.next(), w.next()) {
                (Some("crate"), Some(n)) => {
                    let root = w.next().unwrap_or("").into();
                    let deps: Vec<(String, Option<String>)> = w
                        .map(|d| match d.split_once('=') {
                            Some((a, c)) => (a.into(), Some(c.into())),
                            None => (d.into(), None),
                        })
                        .collect();
                    let deps = deps
                        .into_iter()
                        .map(|(a, c)| {
                            let c = c.filter(|c: &String| p.crates.iter().any(|x| x.name == *c));
                            (a, c)
                        })
                        .collect();
                    p.crates.push(PlanCrate { name: n.into(), root, deps, cfg: vec![] })
                }
                (Some("cfg"), Some(n)) => {
                    let v: Vec<_> = w
                        .map(|c| match c.split_once('=') {
                            Some((k, v)) => (k.to_string(), Some(v.to_string())),
                            None => (c.to_string(), None),
                        })
                        .collect();
                    if let Some(c) = p.crates.iter_mut().find(|c| c.name == n) {
                        c.cfg.extend(v)
                    }
                }
                _ => {}
            }
        }
        p
    }
}
pub const PLAN: &str = "lab.plan";
