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
    /// The one of this number that the header of an impl leaves out.
    Header(u32),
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
    /// `+ 'a` of an object.
    Lasts(Life),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of {
    /// A reference, tuple, slice, struct ..: in the order of the text.
    Parts,
    This,
    /// `(T)`: the one type in the brackets.
    Same,
    /// That number of the parameters of an alias.
    Param(u32),
    Alias(u32),
    /// An associated type, and what its trait is given, as in `Tk::Proj`.
    Item {
        it: u32,
        args: Ty,
    },
    Object,
    Pointer,
    Hidden,
}
/// The trees that are being read.
#[derive(Default)]
pub struct Writer {
    pub on: bool,
    /// Are trees written at all? `on` is off while something else is read.
    pub wanted: bool,
    /// Does a parameter have a node, as in an alias?
    pub params: bool,
    /// Only the trees are read: the types are known.
    pub alone: bool,
    /// What was read is a constant, which has no node.
    pub constant: bool,
    pub nodes: Vec<Node>,
    /// Does the type that is read have a node that says something? And what it is.
    lively: bool,
    of: Option<Of>,
}
impl Writer {
    pub fn writing(params: bool) -> Self {
        Writer { on: true, wanted: true, params, alone: true, ..Default::default() }
    }
    #[inline]
    pub fn life(&mut self, x: Life) {
        self.nodes.push(Node::Life(x));
        self.lively = true;
    }
    /// The lifetime that was read last is that of the object.
    pub fn lasts(&mut self) {
        if let Some(x @ Node::Life(_)) = self.nodes.last_mut() {
            if let Node::Life(life) = *x {
                *x = Node::Lasts(life);
            }
        }
    }
    /// The type is only what stands in brackets: without lifetimes that says nothing.
    pub fn same(&mut self) {
        self.of = Some(Of::Same);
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
        self.a_node(|fx| if fx.marking { fx.ty_marked() } else { fx.ty_unsized1() })
    }
    /// What `f` reads is one type.
    pub(super) fn a_node(&mut self, f: impl FnOnce(&mut Self) -> Ty) -> Ty {
        let at = self.trees.nodes.len();
        self.trees.nodes.push(Node::Nothing);
        let (was, of) = (std::mem::take(&mut self.trees.lively), self.trees.of.take());
        let r = f(self);
        let w = &mut self.trees;
        if std::mem::take(&mut w.constant) {
            w.nodes.truncate(at);
            (w.lively, w.of) = (was, of);
            return r;
        }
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
        let on = self.g.bck != 0;
        (self.trees.on, self.trees.wanted, self.trees.lively, self.trees.of) = (on, on, false, None);
        self.trees.nodes.len()
    }
    /// They end: without a lifetime nothing of them stays.
    pub fn end_said(&mut self, from: usize) {
        (self.trees.on, self.trees.wanted) = (false, false);
        if self.trees.nodes[from..].iter().all(|x| *x == Node::Nothing) {
            self.trees.nodes.truncate(from);
        }
    }
}
/// `-C borrowck=both`: signatures are read in both ways, and it is told where these differ.
pub static BOTH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
