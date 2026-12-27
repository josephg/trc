//! What the text of a type says of lifetimes, written down when the type is read: see
//! docs/research/borrowck-lifetimes.md. A type itself knows nothing of its lifetimes. Beside it stands a tree in the
//! form of the text: an alias, `Self` and an associated type stay what is written there, and what they are is put in
//! later.
use super::*;

/// A lifetime as it is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Life {
    Static,
    /// The name, which the item or a `for<..>` around it declares.
    Named(u32),
    /// Left out, or `'_`.
    LeftOut,
    /// Of an object that names none: what is around it says it.
    Object,
}
/// One node of a tree; a type is followed by what is in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node {
    /// A type in which no lifetime can stand.
    Nothing,
    /// A type; it has so many nodes, itself included.
    Type {
        of: Of,
        nodes: u32,
    },
    Life(Life),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of {
    /// A reference, tuple, slice, struct ..: in the order of the text.
    Parts,
    This,
    Alias(u32),
    /// An associated type, by its number.
    Item(u32),
    Object,
    Pointer,
    Hidden,
}
/// The trees that are being read.
#[derive(Default)]
pub struct Writer {
    pub on: bool,
    pub nodes: Vec<Node>,
    /// Does the type that is read have a node that says something? And what it is.
    lively: bool,
    of: Option<Of>,
}
impl Writer {
    #[inline]
    pub fn life(&mut self, x: Life) {
        self.nodes.push(Node::Life(x));
        self.lively = true;
    }
    #[inline]
    pub fn is(&mut self, of: Of) {
        self.of = Some(of);
        self.lively = true;
    }
}
impl Fx<'_> {
    /// The type at the cursor, with its tree.
    #[inline(never)]
    pub(super) fn ty_said(&mut self) -> Ty {
        let at = self.trees.nodes.len();
        self.trees.nodes.push(Node::Nothing);
        let (was, of) = (std::mem::take(&mut self.trees.lively), self.trees.of.take());
        let r = if self.marking {
            self.ty_marked()
        } else {
            self.ty_unsized1()
        };
        let w = &mut self.trees;
        if w.lively {
            let nodes = (w.nodes.len() - at) as u32;
            w.nodes[at] = Node::Type { of: w.of.take().unwrap_or(Of::Parts), nodes };
        } else {
            w.nodes.truncate(at + 1);
            w.lively = was;
        }
        w.of = of;
        r
    }
    /// The lifetime at the cursor is read.
    pub(super) fn said_life(&mut self) {
        let name = self.t().payload();
        self.trees.life(match name {
            s::STATIC => Life::Static,
            s::UNDERSCORE => Life::LeftOut,
            _ => Life::Named(name),
        });
    }
    /// A path without lifetimes names something with the list `lt`.
    pub(super) fn said_left_out(&mut self, lt: u32) {
        for _ in 0..self.g.lifes_of(lt).len() {
            self.trees.life(Life::LeftOut);
        }
    }
    /// Begins to write trees, of which the first `from` nodes are of others.
    pub fn write_said(&mut self) -> usize {
        (self.trees.on, self.trees.lively, self.trees.of) = (true, false, None);
        self.trees.nodes.len()
    }
    /// They end: without a lifetime nothing of them stays.
    pub fn end_said(&mut self, from: usize) {
        self.trees.on = false;
        if std::env::var("TREES").is_ok() && self.p < crate::X0 {
            self.show_said(from);
        }
        if self.trees.nodes[from..].iter().all(|x| *x == Node::Nothing) {
            self.trees.nodes.truncate(from);
        }
    }
    #[cold]
    fn show_said(&self, from: usize) {
        let mut l = String::new();
        let mut ends = vec![];
        for (i, x) in self.trees.nodes.iter().enumerate().skip(from) {
            while ends.last() == Some(&i) {
                ends.pop();
                l.push_str("] ");
            }
            match x {
                Node::Nothing => l.push_str(". "),
                Node::Type { of, nodes } => {
                    ends.push(i + *nodes as usize);
                    l.push_str(&match of {
                        Of::Alias(_) => "alias[".into(),
                        Of::Item(it) => format!("{}[", self.g.name(self.g.atys[*it as usize].name)),
                        of => format!("{of:?}["),
                    });
                }
                Node::Life(Life::Named(n)) => l.push_str(&format!("'{} ", self.g.name(*n))),
                Node::Life(x) => l.push_str(&format!("{x:?} ")),
            }
        }
        l.push_str(&"] ".repeat(ends.len()));
        eprintln!("TREE {l}");
    }
}
