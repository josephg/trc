# async: design

**Idea.** An async block is a closure whose body can stop. We already compile a closure's body at once into a `Body` of its own, read its captures off the
finished IR, and keep it for instances (closures.md). async adds: one instruction (`YIELD`), one pass over the finished IR of *that body only*, and fields
behind the captures in the type. Backends stay as they are; they see an ordinary fn.

## Surface
- `async [move] { b }` -> `Tk::Closure` with a new kind `CORO`; so `subst`, captures, instances, kept bodies and most of the walks over types serve it unchanged.
- `async fn f(a: A) -> T` -> `fn f(a: A) -> impl Future<Output = T>` with the body `async move { .. }`. The opaque type and the late compilation of all who use it exist
  (opaque.rs). In traits it is the `-> impl Trait` of a trait's fn, which exists too; not object-safe, as in rustc.
- `e.await` -> `IntoFuture::into_future(e)` into a temporary of the statement; then a loop: `poll(Pin(&mut tmp), cx)`; on `Pending` a `YIELD` and again; else the
  payload, and the temporary is dropped. All through the ordinary trait machinery and the real `Future`/`IntoFuture`/`Poll` of core. Only `CORO: Future` is built in, as `Fn*` is
  for closures; a call of a known future is a direct call.
- `return` and `?` in the block work as in a closure; `break` out of it is E0267, `.await` outside E0728, `async fn main` E0752.

## The body
One fn `poll(self: *mut Fut, cx) -> Poll<T>`:
```
switch self.state { 0: start; 1: TRAP (resumed after completion); k: goto Rk }
YIELD k:  save registers' locals; state = k; return Pending
Rk:       restore them; if cx == null goto Ck; ..go on
Ck:       drop all that is in scope here, state = 1, return
```
**Dropping half way is the same fn with `cx = null`.** At the `.await` the body pass emits the drops of `Ck` exactly as it does for a `return` (`exit_far`); the
schedule, moves, flags and `elab` need nothing new. The order is rustc's: I tried `async fn args(a, _, b, (c, d))`: dropped before the first poll 1 2 3 4 5 (captures, in order);
after it, last variable first, 9 5 4 3 2 1. Drop glue of a `CORO`: state 0 -> captures; else -> `poll(self, null)`; nothing if neither captures nor saved locals need drop.
Price: a compare per resume. A separate drop fn would copy the body.

## What lives across, and where
A pass `coro` after the block is read, on its IR:
1. *Registers.* A label ends the reach of a temporary: what is used after it becomes a local (`CROSS`). `YIELD` does the same. So after the pass over tokens **only locals live across**.
   Liveness over the blocks says which; they are stored at `YIELD` and loaded at `Rk`, and stay in registers in between.
2. *Memory* (aggregates, or address taken). These live *in the future from the start*, never copied, so borrows across an `.await` stay valid because the future is pinned.
   Saved is a local that is live at a `YIELD`; if it was borrowed, one whose scope is still open there. The body pass notes the ends of scopes, in async bodies only.
   A borrowed variable stays saved even if it has been moved out: rustc does so, and `Send` shows it.
3. The body is then written out anew with the switch, saves and restores, and `FIELD self, n` for the address of each saved memory local. (Instructions refer to each other by index, so
   nothing can be inserted; but one body can be renumbered in one linear pass.) `FIELD` is resolved per instance: generic bodies work without more.
4. *wasm*: `goto Rk` into a loop is not possible there. For that target the switch goes to the head of the outermost loop round `Rk`, and each such head switches again.

**Layout** (`compute_layout`, `Clo::at`): captures, state, what more than one state needs; behind that, from the same offset for each state, what only it needs. Two locals that are ever there at once must not both be in rooms of different
states; then the one in more such pairs goes to the front, as in rustc. Sizes are rustc's or smaller. Smaller where rustc keeps drop flags for unwinding (with `-C panic=abort` most of them go there too), and because
a captured argument *is* the variable: rustc copies arguments into locals (`[u8; 100]` across an await: 202 bytes there, about 102 here).

## `Send` and friends
Auto traits: of the captures and the types of saved locals. Checked against rustc: `drop(r)` before the await -> `Send`; `use_(&r); drop(r)` -> not; `let k = *r` -> not;
moved on one of two paths -> not. Obligations on a block of the same fn wait for the end of that fn, as for closures; on an `async fn`, for all bodies, as for any `impl Trait`.
Never `Unpin`, `Copy` or `Clone`.

## Recursion
A future that holds itself has no size: `endless` (opaque.rs) walks captures today and saved locals then: E0733. `Box::pin(f())` ends it; `needs_drop` of a cycle answers yes.

## Async closures
`async |x| b` = a closure whose result is the block `b`, which owns the arguments (`Coro::asy`). The captures of the block are found first, as if without `move`. If the closure is `move` and the block moves an outer variable out, once more with `move`: all goes into
the future, `FnOnce`. If it is `move` and the block has something by reference, it refers to the closure: the closure *lends* (`Clo::lends`: of the closure 1, of its future the closure's id + 1). Called by reference that is all.
Called by value, the closure must live as long as the future. rustc makes a second body for that; we keep one: behind its fields such a future has room for the closure and an address (`G::room`), 0 when made. The instance `FONCE` of the closure calls the
body and moves the closure into that room (`keep`). The first `poll` (`FBEGIN`) turns the references into the old closure into ones into the room, when the future no longer moves; the end or the drop of the future drops it (`FEND`). Costs only these futures something.
`AsyncFn*` are traits of core.rs with an impl for each fn whose result is a future; there `Fx::lend_ok` lets closures through that lend and are thus no `FnMut`.

## Zig and Go
From memory, not measured. Zig (before 0.11) made the frame a type of known size as here, and suffered because LLVM decided late what was in it: size must follow from our own IR,
never from register allocation. That is why liveness is over locals and not over machine registers. Go grows stacks and needs a runtime; Rust promises neither, so nothing to take.

## Cost
Without async: 0 instructions in the pass over tokens. `async` is a keyword reached only where an expression or item begins with one, `.await` only after `.` and a keyword; scopes are noted
only if the body is async; layouts and drop glue ask for the kind only within `Tk::Closure`. To be shown with r100, r1m, k100, m1.

## `gen`, coroutines, `async gen`
The same pass and the same drop glue; `Flow` (fx.rs) says which kind a body is and what it yields and returns. `coro::ready` makes what a poll gives: `Poll`, `Option`, `CoroutineState` or `Poll<Option>`.
- `yield e` writes the result, a `YIELD`, and at its label takes the new argument (`arrived`): that of a coroutine is a parameter each time, so no field unless it lives on.
- Dropped is a future by a poll with a null context. The others have no pointer to say it with: there the state gets its highest bit first.
- `#[coroutine]` closures are read as closures (clo.rs) whose body is a flow; `static` ones and `async gen` are not `Unpin`, plain ones and `gen` are. `iter!` is an ordinary closure that returns a `gen` block.
- A second call after the end: `gen` and `async gen` give `None` for ever, a coroutine panics.
- Temporaries end with their statement (`temps_end`), so that those before and behind a `yield` can share a place and those that cross none take none.

## Order, one commit each
1. Blocks and `async fn`, `.await`, no drops; executors by hand in tests; three targets. 2. Drops, with a generator that cancels at each point and compares with rustc (dropfuzz).
3. `Send`, layout, sizes, errors. 4. Traits, `dyn Future`, recursion. 5. Async closures. Needs `Future`, `Pin`, `Poll`, `Context`, `Waker` of aafbb.

## As built
A trait's `async fn` has an associated type without a name, as `-> impl` has; its place is that of the parameters (`Collect::types_in_result` in walk/impls.rs, `Fx::future_of`). The rest is what opaque.rs does for any `impl Trait` in the result of a trait's fn.
coro.rs. `coroutine` reads the body, `suspend` writes an `.await`, `states` is the pass over the finished IR, `drop_coro` the drop glue (`FCORO`), `in_scope` and `scope_ends` note what `Send` and the layout need to know.
Decided: a captured argument is the variable. Panics do not unwind yet, so there is no poisoned state (2); the number is kept free, and drop flags that only unwinding needs are not saved.
