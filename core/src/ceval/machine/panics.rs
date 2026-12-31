//! How a constant fails while it runs, and what is said then.
use super::*;
use crate::places::pn;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// rustc's lint `long_running_const_eval`, which is an error unless allowed: at most so many calls and rounds of loops
/// may a constant take, or with `-Z tiny-const-eval-limit` only `TINY`.
pub static LIMIT: AtomicU32 = AtomicU32::new(2_000_000);
pub const TINY: u32 = 20;

/// What is said where nothing better is known.
pub const OVERFLOWS: &str = "constant evaluation overflows or panics";

impl Machine<'_> {
    pub fn bad(&self, message: impl Into<String>) -> ! {
        CompileError::new(self.tok(), message).because(Why::OfRun { is_ours: false }).raise()
    }
    /// It does what only this compiler can't.
    #[cold]
    pub fn bad_for_us(&self, message: impl Into<String>) -> ! {
        CompileError::new(self.tok(), message).because(Why::OfRun { is_ours: true }).raise()
    }
    /// Where the statement of the initialiser is that is running.
    #[cold]
    pub fn tok(&self) -> u32 {
        let mark = self.start.marks.iter().rev().find(|m| m.0 <= self.at);
        mark.map_or(self.start.tk, |m| m.1)
    }
    /// `v` is used as if it were all there.
    #[cold]
    pub fn not_whole(&self, v: Value) -> ! {
        self.bad(if v.is_of_pointer() {
            "unable to turn pointer into integer"
        } else {
            "using uninitialized data, but this operation requires initialized memory"
        })
    }

    /// A call, or a jump back.
    pub fn step(&mut self) {
        self.steps += 1;
        if self.steps >= LIMIT.load(Relaxed) {
            self.takes_long();
        }
    }
    /// Only a lint: what allows it, or has it warn, may take its time.
    #[cold]
    fn takes_long(&mut self) {
        if !self.g.writes("long_running_const_eval") {
            self.bad("constant evaluation is taking a long time");
        }
        self.steps = 0;
    }

    /// An operator overflows. In a promoted constant itself that is no error yet, and the result does not matter.
    #[cold]
    pub fn overflow(&mut self, why: impl FnOnce() -> String) -> i64 {
        if !self.start.is_promoted || self.depth != 0 {
            self.bad(why());
        }
        self.overflows = true;
        0
    }

    #[cold]
    pub fn panicked(&self, message: Option<String>) -> ! {
        self.bad(match message {
            Some(text) => format!("evaluation panicked: {text}"),
            None => "evaluation panicked".into(),
        })
    }
    /// What the panic of `trap` says, which our own code for `panic!` and `assert!` made.
    #[cold]
    pub fn message_of(&self, trap: &Inst, at: At) -> Option<String> {
        let g = self.g;
        match at.what() {
            // In a constant the message is not looked at before.
            pn::EXPLICIT if trap.b > 1 && g.tok(trap.b) == odd::TRAP => crate::spans::panic_text(g, trap.b),
            pn::EXPLICIT => Some("explicit panic".into()),
            pn::TEXT => Some(String::from_utf8_lossy(&g.ob(trap.a as usize).bytes).into_owned()),
            pn::COND => {
                let mut text = "assertion failed: ".to_string();
                g.write_text(trap.a, trap.a.wrapping_add(trap.b), &mut text);
                Some(text)
            }
            _ => None,
        }
    }
    /// The text of the `fmt::Arguments` at `p`. In a constant they are a `str`, or a template whose arguments are
    /// some.
    #[cold]
    pub fn message_at(&self, p: Value) -> Option<String> {
        let word = |p: Value, i: usize| self.load_word(p, i as u32 * self.g.pw);
        let (template, args) = (word(p, 0), word(p, 1));
        if let Some(odd) = args.as_number().filter(|n| n & 1 != 0) {
            return self.str_at(template, odd as usize >> 1);
        }
        let byte = |at: usize| self.load(template, at as u32, 1, false).bits() as usize;
        let (mut text, mut at, mut arg) = (String::new(), 0, 0);
        loop {
            let (head, len) = match byte(at) {
                0 => return Some(text),
                0x80 => (3, byte(at + 1) | byte(at + 2) << 8),
                0xC0 => {
                    let value = word(args, 2 * arg);
                    text += &self.str_at(word(value, 0), word(value, 1).bits() as usize)?;
                    arg += 1;
                    (1, 0)
                }
                n if n < 0x80 => (1, n),
                _ => return None,
            };
            text += &self.str_at(template.moved((at + head) as i64), len)?;
            at += head + len;
        }
    }
    #[cold]
    fn str_at(&self, start: Value, len: usize) -> Option<String> {
        let byte = |i: usize| self.load(start, i as u32, 1, false).bits() as u8;
        String::from_utf8((0..len).map(byte).collect()).ok()
    }
}
