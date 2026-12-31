//! The small tree of a statement. Blocks within it are left as they are: their statements get trees of their own when
//! the walk comes to them.

use crate::code::BinOp;
use crate::pat::PatId;
use crate::types::Ty;
use derust_traits::items::CoroutineKind;

id_or_none!(NodeId);

/// Nodes within another, as a range of `Nodes::lists`.
#[derive(Clone, Copy, Default)]
pub struct NodeList {
    from: u32,
    len: u32,
}

impl NodeList {
    pub fn len(self) -> u32 {
        self.len
    }
}

/// The parameters of a closure, as a range of `Nodes::params`.
#[derive(Clone, Copy)]
pub struct ParamList {
    from: u32,
    len: u32,
}

/// A parameter of a closure, with the type that is written.
pub type ClosureParam = (PatId, Option<Ty>);

#[derive(Clone, Copy)]
pub struct ClosureNode {
    pub is_async: bool,
    pub is_move: bool,
    pub params: ParamList,
    pub ret: Option<Ty>,
    pub body: NodeId,
}

/// What stands behind the `if` of an arm.
#[derive(Clone, Copy)]
pub enum Guard {
    None,
    /// Only a value.
    Value(NodeId),
    /// With a `let` in it.
    Conds(NodeList),
}

/// Numbers without a type of their own are tokens.
#[derive(Clone, Copy)]
pub enum Node {
    /// What is wrong with it was said.
    Error,
    Literal,
    SelfValue,
    Path,
    Macro,
    Block,
    /// In brackets, or what a macro got as an expression.
    Group(NodeId),
    Unit,
    Tuple(NodeList),
    Array(NodeList),
    Repeat {
        of: NodeId,
        len: u32,
    },
    Negate(NodeId),
    Not(NodeId),
    Deref(NodeId),
    Borrow {
        mutable: bool,
        /// `&&x`
        double: bool,
        of: NodeId,
    },
    RawBorrow {
        mutable: bool,
        of: NodeId,
    },
    Binary {
        op: BinOp,
        sign: u32,
        lhs: NodeId,
        rhs: NodeId,
    },
    /// `&&` and `||`
    Logic {
        and: bool,
        lhs: NodeId,
        rhs: NodeId,
    },
    Range {
        from: Option<NodeId>,
        to: Option<NodeId>,
        closed: bool,
    },
    Assign {
        op: Option<BinOp>,
        sign: u32,
        lhs: NodeId,
        rhs: NodeId,
    },
    /// `type_ascribe!(a, T)`
    Ascribe {
        of: NodeId,
        to: Ty,
    },
    Cast {
        of: NodeId,
        to: Ty,
        sign: u32,
    },
    Question(NodeId),
    Index {
        of: NodeId,
        index: NodeId,
    },
    Call {
        callee: NodeId,
        args: NodeList,
    },
    /// Type arguments may follow the name.
    Method {
        receiver: NodeId,
        name: u32,
        args: NodeList,
    },
    Field {
        of: NodeId,
        name: u32,
    },
    /// Branches, and a block if there is an `else`.
    If(NodeList),
    Branch {
        conds: NodeList,
        block: u32,
    },
    /// In a condition.
    Let {
        pat: PatId,
        of: NodeId,
    },
    Match {
        of: NodeId,
        arms: NodeList,
    },
    Arm {
        pat: PatId,
        guard: Guard,
        body: NodeId,
    },
    Loop {
        name: Option<u32>,
        block: u32,
    },
    While {
        name: Option<u32>,
        conds: NodeList,
        block: u32,
    },
    For {
        name: Option<u32>,
        pat: PatId,
        of: NodeId,
        block: u32,
    },
    /// `'name: { .. }`
    Labeled {
        name: u32,
        block: u32,
    },
    /// `try { .. }`
    Try {
        block: u32,
    },
    Return(Option<NodeId>),
    Break {
        name: Option<u32>,
        of: Option<NodeId>,
    },
    Continue {
        name: Option<u32>,
    },
    Closure(ClosureNode),
    /// `async move { .. }`, `gen { .. }`, `async gen { .. }`
    Async {
        kind: CoroutineKind,
        is_move: bool,
        block: u32,
    },
    /// `#[coroutine] static |x| ..`
    Coroutine {
        of: ClosureNode,
        is_static: bool,
    },
    Yield(Option<NodeId>),
    /// `of.await`
    Await {
        of: NodeId,
        name: u32,
    },
    /// `const { .. }`, with the block.
    ConstBlock(NodeId),
    /// `base`: `..base`.
    Struct {
        fields: NodeList,
        base: Option<NodeId>,
    },
    /// A field of a struct; `None`: `S { name }`.
    Init {
        name: u32,
        of: Option<NodeId>,
    },
}

#[derive(Clone, Copy)]
pub struct NodeAt {
    pub node: Node,
    /// Its tokens.
    pub first: u32,
    pub last: u32,
}

/// The nodes of the statements that are read now, each behind those of the statement around it.
#[derive(Default)]
pub struct Nodes {
    all: Vec<NodeAt>,
    lists: Vec<NodeId>,
    params: Vec<ClosureParam>,
    /// The lists that are being read, each behind the one that it lies in.
    begun: Vec<NodeId>,
}

/// A list that is being read: where it begins in `begun`.
pub struct BegunList(usize);

/// How many nodes there were.
pub struct NodeMark {
    all: usize,
    lists: usize,
    params: usize,
}

impl std::ops::Index<NodeId> for Nodes {
    type Output = NodeAt;
    fn index(&self, id: NodeId) -> &NodeAt {
        &self.all[id.index()]
    }
}

impl Nodes {
    pub fn clear(&mut self) {
        self.begun.clear();
        self.truncate(NodeMark { all: 0, lists: 0, params: 0 })
    }
    pub fn mark(&self) -> NodeMark {
        NodeMark { all: self.all.len(), lists: self.lists.len(), params: self.params.len() }
    }
    /// Forgets the nodes of a statement.
    pub fn truncate(&mut self, to: NodeMark) {
        self.all.truncate(to.all);
        self.lists.truncate(to.lists);
        self.params.truncate(to.params);
    }
    pub fn add(&mut self, node: Node, first: u32, last: u32) -> NodeId {
        self.all.push(NodeAt { node, first, last });
        NodeId::new(self.all.len() - 1)
    }
    /// Begins a list, whose nodes come one by one: lists that lie within it begin and end meanwhile. Behind the last
    /// one `end_list`.
    pub fn begin_list(&self) -> BegunList {
        BegunList(self.begun.len())
    }
    pub fn put_in_list(&mut self, node: NodeId) {
        self.begun.push(node);
    }
    pub fn end_list(&mut self, BegunList(from): BegunList) -> NodeList {
        let list = NodeList { from: self.lists.len() as u32, len: (self.begun.len() - from) as u32 };
        self.lists.extend(self.begun.drain(from..));
        list
    }
    pub fn add_params(&mut self, params: &[ClosureParam]) -> ParamList {
        self.params.extend_from_slice(params);
        ParamList { from: (self.params.len() - params.len()) as u32, len: params.len() as u32 }
    }
    /// The one with number `i` of a list.
    pub fn nth(&self, list: NodeList, i: u32) -> NodeId {
        self.lists[(list.from + i) as usize]
    }
    pub fn params(&self, list: ParamList) -> &[ClosureParam] {
        &self.params[list.from as usize..][..list.len as usize]
    }
}
