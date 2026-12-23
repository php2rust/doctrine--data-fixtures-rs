//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Sorter/VertexTest.php

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::sorter::{Vertex, VertexState};
use php2rust_doctrine_orm::mapping::ClassMetadata;

#[test]
fn testNode() {
    let value = Arc::new(ClassMetadata::new("\\Sample\\Entity", None, None));
    let node = Vertex::new(Arc::clone(&value));

    assert!(Arc::ptr_eq(&value, &node.value));
    assert_eq!(node.state, VertexState::NotVisited);
    assert_eq!(node.dependency_list, Vec::<String>::new());
}
