# async: design

One mechanism, the **coroutine**, carries async blocks and fns, async closures and async fns in traits. The kinds differ only in what the reader writes.

## The reader makes a coroutine out of a block (`core/body/src/coroutine.rs`)
- `async { b }` is read like a closure without parameters: a fn of its own in `Code::fns`, with captures, drops and events as those have. What is left of its captures ends the chains.
- One instruction, `Yield`: gives operand `a` to whoever calls, and rests. `FnCode::rests[b]` says at which label it goes on, where the argument of the next call goes, and what is dropped if there is none. For drops it is a way out like `Return`.
- **What a call gives is written by the reader** as ordinary enums: `Poll::Pending` at an `await`, `Poll::Ready(v)` at the end. The passes behind know no kinds, but for what a call after the end says.
- `e.await`: `into_future(e)` into a temporary that ends with the await; label P: poll it; if it is ready, its value, else a `Yield` that goes on **at P**. So an await is no loop.
- `async fn`: the fn makes one coroutine that takes all parameters, in order; the patterns are bound within it.

## What it keeps (`core/lower/src/resting.rs`)
By rustc's rule: a local is kept at a `Yield` if its scope is open, it has a value that was not moved away, and it is used later or was ever lent. A plain result of an instruction that is used behind a `Yield` counts like a local. From this come the types for `Send`, the fields, and which fields share room: those of one `Yield` alone that are never there together with one of another, not even while that is written. A captured value that is moved into a local as a whole stays where it is.

## States (`core/lower/src/states.rs`)
A kept local **has its home in the state from the start**, behind the pointer to `self`, as a captured variable has. Nothing is copied at an `await`, borrows stay valid as the future is pinned, and later passes see plain memory. The fn is `poll(self, arg)`:

    n = self.number; self.number = 2
    0 begins, 1 has ended, 2 a panic went through, 3.. goes on, with the highest bit: is dropped

- As 2 is written first, a panic needs no code of its own.
- **Loops keep one way in**, for the optimiser and for wasm: a place to go on within a loop is reached through its head, which asks a register once in each round. Only loops with an `await` in them pay.
- **Dropped halfway:** the drop glue (`FCORO`) sets the highest bit and calls the same fn, which drops what that `Yield` names, or the captures if it has not begun.
- Drop flags of kept values have a byte in the state, too, and are read back.

Type: `Kind::Coroutine` of the solver, `Tk::Closure` with the kind `CloKind::Async` behind it. Fields: captures, number, what is kept, flags. The solver asks `Send` of a coroutine of the same body when all bodies are read (`Checked::later`).

## Async closures
`async |x| b` is a closure that gives a coroutine which owns the arguments. If that refers to what the closure holds, the closure *lends*: it has `AsyncFn` or `AsyncFnMut`, but not `Fn`. So each has a second form (`FnCode::whole`, `Clo::whole`): a closure and a coroutine with the same instructions, whose coroutine takes along what the closure holds. It is what the traits `Fn` and calls by value see. The solver has both in `Kind::AsyncClosure`. rustc does the same with its "by-move body".

## The other kinds
`Ways` (`core/body/src/coroutine.rs`) says what goes in and out of each:

| | takes | each call gives | after the end |
|---|---|---|---|
| `async` | `&mut Context` | `Poll<T>` | panics |
| `gen` | nothing | `Option<Y>` | `None` |
| `async gen` | `&mut Context` | `Poll<Option<Y>>` | `Ready(None)` |
| `#[coroutine]` | the closure's parameter | `CoroutineState<Y, T>` | panics |

`Coroutine::ended` holds the constant of the last column. The value of a `yield` is a local of its own, which the next call fills (`Rest::takes`); it is written while all that rests is still there, so it shares no room with that. `gen` blocks and `#[coroutine]` closures can be moved unless they are `static`.

`format_args!` in a coroutine gets its memory from the reader, a temporary like any `&temp` (`FormatRoom::Given`), as an `Arguments` may be there over an `await`.

## Not there yet
- Sizes: the mark for a drop takes the highest bit of the number, so from 125 places to rest on it has two bytes, where rustc needs one up to 253. `coroutine/size-moved-locals` is one byte larger than with rustc.
- `type_name` of what an async closure gives by value lacks `{{call_once}}`.
- arm64 and FreeBSD are not tried.
