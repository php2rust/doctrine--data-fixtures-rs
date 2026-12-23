//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/LoaderTest.php

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::{AbstractLoader, Loader};

use crate::common::fixtures::{EmptyFixture, MY_FIXTURE_1, NOT_A_FIXTURE, directory, register};
use crate::common::mocks::MockFixture;

/// A loader with the three fixtures of the test file.
fn loader() -> Loader {
    register();
    let mut loader = Loader::new();
    for fixture in [
        EmptyFixture::plain("Doctrine\\Tests\\Common\\DataFixtures\\DummyFixtureOne"),
        EmptyFixture::plain("Doctrine\\Tests\\Common\\DataFixtures\\DummyFixtureTwo"),
        // SharedDummyFixture
        Arc::new(MockFixture {
            is_shared: true,
            ..MockFixture::default()
        }),
    ] {
        loader.add_fixture(fixture).unwrap();
    }
    loader
}

fn assert_count(expected: usize, loader: &Loader) {
    assert_eq!(loader.get_fixtures().unwrap().len(), expected);
}

#[test]
fn testLoadFromDirectory() {
    let mut loader = loader();

    assert_count(3, &loader);

    loader.load_from_directory(&directory()).unwrap();
    assert_count(7, &loader);
    assert!(loader.is_transient(NOT_A_FIXTURE).unwrap());
    assert!(!loader.is_transient(MY_FIXTURE_1).unwrap());
}

#[test]
fn testLoadFromFile() {
    let mut loader = loader();

    assert_count(3, &loader);

    loader
        .load_from_file(&directory().join("MyFixture1.php"))
        .unwrap();
    assert_count(4, &loader);
    loader
        .load_from_file(&directory().join("NotAFixture.php"))
        .unwrap();
    assert_count(4, &loader);
    loader
        .load_from_file(&directory().join("MyFixture2.php"))
        .unwrap();
    assert_count(5, &loader);
    assert!(loader.is_transient(NOT_A_FIXTURE).unwrap());
    assert!(!loader.is_transient(MY_FIXTURE_1).unwrap());
}

#[test]
fn testGetFixture() {
    register();
    let mut loader = Loader::new();
    loader
        .load_from_file(&directory().join("MyFixture1.php"))
        .unwrap();

    let fixture = loader.get_fixture(MY_FIXTURE_1).unwrap();

    assert_eq!(fixture.class(), MY_FIXTURE_1);
}
