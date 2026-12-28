//! TRIAL, thrown away: what the lab of `core/body` reads of rustc's driver, as a library.
#[path = "../../body/lab/src/load.rs"]
pub mod load;
#[path = "../../body/lab/src/world.rs"]
pub mod world;

pub use derust_body as body;
pub use derust_traits as solver;
pub use derust_traits_world::ItemNumber;
