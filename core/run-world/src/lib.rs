//! TRIAL, thrown away: what the lab of `core/body` reads of rustc's driver, as a library.
#[path = "../../body/lab/src/load.rs"]
pub mod load;
#[path = "../../body/lab/src/world.rs"]
pub mod world;

pub use derust_body as body;
/// Under another name than the compiler's own module.
pub use traits as solver;
