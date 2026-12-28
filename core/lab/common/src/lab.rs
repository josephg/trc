//! What a lab is.

use crate::code::Checked;
use crate::facts::Facts;
use crate::world::{BodyId, World};

/// One way to check bodies. A value of it is for one `World`: what threads share, like answers that others may use
/// again, is in it, and begins empty. Nothing is in a `static`.
pub trait Lab: Send + Sync {
    /// Memory that one thread keeps from body to body. Nothing in it may be seen in a result.
    type Worker: Send;

    fn name(&self) -> &'static str;

    /// Once per thread. The time that counts includes this and the making of the lab itself.
    fn worker(&self, world: &World) -> Self::Worker;

    /// Checks one body. This is what is timed.
    ///
    /// With `facts` it does the same work and also says what it found; its result must not differ. That is not timed.
    fn check(&self, worker: &mut Self::Worker, world: &World, body: BodyId, facts: Option<&mut Facts>) -> Checked;

    /// Numbers that only this lab knows, since the last call: jumps, open choices, time per step, and so on.
    /// They are printed as they are. Asked for in a run of its own, so they may cost time.
    fn notes(&self, _worker: &mut Self::Worker) -> Vec<(String, f64)> {
        Vec::new()
    }
}
