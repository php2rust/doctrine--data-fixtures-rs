//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Sorter/TopologicalSorterTest.php

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::exception::CIRCULAR_REFERENCE_EXCEPTION;
use php2rust_doctrine_data_fixtures::sorter::TopologicalSorter;
use php2rust_doctrine_orm::mapping::ClassMetadata;

use crate::common::assert_thrown;

/// A sorter with the nodes `1` to `count`, and the nodes.
fn sorter(
    allow_cyclic_dependencies: bool,
    count: usize,
    dependencies: &[(&str, &str)],
) -> (TopologicalSorter, Vec<Arc<ClassMetadata>>) {
    let mut sorter = TopologicalSorter::new(allow_cyclic_dependencies);
    let nodes: Vec<_> = (1..=count)
        .map(|number| {
            let name = number.to_string();
            let node = Arc::new(ClassMetadata::new(name.as_str(), None, None));
            sorter.add_node(&name, Arc::clone(&node));
            node
        })
        .collect();
    for (from, to) in dependencies {
        sorter.add_dependency(from, to).unwrap();
    }
    (sorter, nodes)
}

/// `assertSame($correctList, $sorter->sort())`, with the numbers of the
/// nodes.
fn assert_sorted(sorter: &mut TopologicalSorter, nodes: &[Arc<ClassMetadata>], correct: &[usize]) {
    let list = sorter.sort().unwrap();
    assert_eq!(list.len(), correct.len());
    for (node, number) in list.iter().zip(correct) {
        assert!(Arc::ptr_eq(node, &nodes[number - 1]), "{number}");
    }
}

#[test]
fn testSuccessSortLinearDependency() {
    let (mut sorter, nodes) = sorter(true, 5, &[("1", "2"), ("2", "3"), ("3", "4"), ("5", "1")]);

    assert_sorted(&mut sorter, &nodes, &[4, 3, 2, 1, 5]);
}

#[test]
fn testSuccessSortMultiDependency() {
    let (mut sorter, nodes) = sorter(
        true,
        5,
        &[("3", "2"), ("3", "4"), ("3", "5"), ("4", "1"), ("5", "1")],
    );

    assert_sorted(&mut sorter, &nodes, &[1, 2, 4, 5, 3]);
}

#[test]
fn testSortCyclicDependency() {
    let (mut sorter, nodes) = sorter(true, 3, &[("1", "2"), ("2", "3"), ("3", "1")]);

    assert_sorted(&mut sorter, &nodes, &[3, 2, 1]);

    sorter.sort().unwrap();
}

#[test]
fn testFailureSortCyclicDependency() {
    let (mut sorter, _) = sorter(false, 3, &[("1", "2"), ("2", "3"), ("3", "1")]);

    assert_thrown(
        sorter.sort(),
        CIRCULAR_REFERENCE_EXCEPTION,
        "Graph contains cyclic dependency between the classes \"3\" and\n \"1\".",
    );
}

#[test]
fn testNoFailureOnSelfReferencingDependency() {
    let (mut sorter, nodes) = sorter(
        true,
        5,
        &[("1", "2"), ("1", "1"), ("2", "3"), ("3", "4"), ("5", "1")],
    );

    assert_sorted(&mut sorter, &nodes, &[4, 3, 2, 1, 5]);
}

#[test]
fn testFailureSortMissingDependency() {
    let (mut sorter, _) = sorter(true, 1, &[("1", "2")]);

    assert_thrown(
        sorter.sort(),
        "RuntimeException",
        "has a dependency of fixture \"2\", but it not listed to be loaded.",
    );
}
