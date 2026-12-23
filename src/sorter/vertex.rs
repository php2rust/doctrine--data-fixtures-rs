//! `Vertex`: a node of the [`TopologicalSorter`](super::TopologicalSorter).
//!
//! Upstream: doctrine/data-fixtures src/Sorter/Vertex.php

#[expect(
    clippy::disallowed_types,
    reason = "class metadata are PHP objects, shared with the metadata factory"
)]
use std::sync::Arc;

use php2rust_doctrine_orm::mapping::ClassMetadata;

/// `Vertex::$state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexState {
    /// `Vertex::NOT_VISITED`.
    NotVisited = 0,
    /// `Vertex::IN_PROGRESS`.
    InProgress = 1,
    /// `Vertex::VISITED`.
    Visited = 2,
}

/// `Doctrine\Common\DataFixtures\Sorter\Vertex`.
#[derive(Debug)]
#[expect(
    clippy::disallowed_types,
    reason = "class metadata are PHP objects, shared with the metadata factory"
)]
pub struct Vertex {
    /// How far the sort is with this node.
    pub state: VertexState,
    /// Actual node value.
    pub value: Arc<ClassMetadata>,
    /// The node dependencies, as hashes.
    pub dependency_list: Vec<String>,
}

#[expect(
    clippy::disallowed_types,
    reason = "class metadata are PHP objects, shared with the metadata factory"
)]
impl Vertex {
    /// `new Vertex($value)`.
    #[must_use]
    pub const fn new(value: Arc<ClassMetadata>) -> Self {
        Self {
            state: VertexState::NotVisited,
            value,
            dependency_list: Vec::new(),
        }
    }
}
