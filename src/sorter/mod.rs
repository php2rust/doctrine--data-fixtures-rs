//! `Doctrine\Common\DataFixtures\Sorter`: internal to data-fixtures.
//!
//! Upstream: none

mod topological_sorter;
mod vertex;

pub use topological_sorter::TopologicalSorter;
pub use vertex::{Vertex, VertexState};
