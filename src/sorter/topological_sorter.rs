//! `TopologicalSorter`: an ordering algorithm for directed graphs (DG)
//! and/or directed acyclic graphs (DAG), by a depth-first search (DFS) of
//! the graph built in memory.
//!
//! This algorithm has a linear running time based on nodes (V) and
//! dependencies between the nodes (E), resulting in a computational
//! complexity of O(V + E).
//!
//! Upstream: doctrine/data-fixtures src/Sorter/TopologicalSorter.php

#![expect(
    clippy::disallowed_types,
    reason = "class metadata are PHP objects, shared with the metadata factory"
)]

use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_orm::mapping::ClassMetadata;

use super::vertex::{Vertex, VertexState};
use crate::exception::circular_reference;

/// `Doctrine\Common\DataFixtures\Sorter\TopologicalSorter`.
#[derive(Debug)]
pub struct TopologicalSorter {
    /// The nodes (aka. vertex), in the order they were added.
    node_list: Vec<Vertex>,
    /// The place of each hash in `node_list`.
    hashes: HashMap<String, usize>,
    /// The calculated nodes during the sorting process.
    sorted_node_list: Vec<Arc<ClassMetadata>>,
    /// Allow or not cyclic dependencies.
    allow_cyclic_dependencies: bool,
}

impl Default for TopologicalSorter {
    /// `new TopologicalSorter()`: cyclic dependencies are allowed.
    fn default() -> Self {
        Self::new(true)
    }
}

impl TopologicalSorter {
    /// `new TopologicalSorter($allowCyclicDependencies)`.
    #[must_use]
    pub fn new(allow_cyclic_dependencies: bool) -> Self {
        Self {
            node_list: Vec::new(),
            hashes: HashMap::new(),
            sorted_node_list: Vec::new(),
            allow_cyclic_dependencies,
        }
    }

    /// Adds a new node (vertex) to the graph, assigning its hash and value.
    pub fn add_node(&mut self, hash: &str, node: Arc<ClassMetadata>) {
        let vertex = Vertex::new(node);
        if let Some(&index) = self.hashes.get(hash) {
            self.node_list[index] = vertex;
        } else {
            self.hashes.insert(hash.to_owned(), self.node_list.len());
            self.node_list.push(vertex);
        }
    }

    /// Checks the existence of a node in the graph.
    #[must_use]
    pub fn has_node(&self, hash: &str) -> bool {
        self.hashes.contains_key(hash)
    }

    /// Adds a new dependency (edge) to the graph using their hashes.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when there is no node `from_hash`.
    pub fn add_dependency(&mut self, from_hash: &str, to_hash: &str) -> Result<(), Thrown> {
        let Some(&index) = self.hashes.get(from_hash) else {
            return Err(Thrown::new(
                "Error",
                "Attempt to assign property \"dependencyList\" on null",
                0,
            ));
        };
        self.node_list[index]
            .dependency_list
            .push(to_hash.to_owned());
        Ok(())
    }

    /// Returns a valid order list of all current nodes.
    /// The desired topological sorting is the postorder of these searches.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a dependency that is not a node, a
    /// `CircularReferenceException` for a cycle that is not allowed.
    pub fn sort(&mut self) -> Result<Vec<Arc<ClassMetadata>>, Thrown> {
        for index in 0..self.node_list.len() {
            if self.node_list[index].state == VertexState::NotVisited {
                self.visit(index)?;
            }
        }

        self.node_list.clear();
        self.hashes.clear();
        Ok(mem::take(&mut self.sorted_node_list))
    }

    /// Visits a given node definition for reordering.
    fn visit(&mut self, definition: usize) -> Result<(), Thrown> {
        self.node_list[definition].state = VertexState::InProgress;

        for dependency in self.node_list[definition].dependency_list.clone() {
            let Some(&child_definition) = self.hashes.get(&dependency) else {
                return Err(Thrown::new(
                    "RuntimeException",
                    format!(
                        "Fixture \"Doctrine\\ORM\\Mapping\\ClassMetadata\" has a dependency of fixture \"{dependency}\", but it not listed to be loaded."
                    ),
                    0,
                ));
            };

            // allow self referencing classes
            if definition == child_definition {
                continue;
            }

            match self.node_list[child_definition].state {
                VertexState::Visited => {}
                VertexState::InProgress => {
                    if !self.allow_cyclic_dependencies {
                        return Err(circular_reference(format!(
                            "Graph contains cyclic dependency between the classes \"{}\" and\n \"{}\". An example of this problem would be the following:\nClass C has class B as its dependency. Then, class B has class A has its dependency.\nFinally, class A has class C as its dependency.",
                            self.node_list[definition].value.read().get_name(),
                            self.node_list[child_definition].value.read().get_name(),
                        )));
                    }
                }
                VertexState::NotVisited => self.visit(child_definition)?,
            }
        }

        let definition = &mut self.node_list[definition];
        definition.state = VertexState::Visited;
        self.sorted_node_list.push(Arc::clone(&definition.value));
        Ok(())
    }
}
