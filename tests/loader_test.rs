//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/LoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::loader::FIXTURE_INTERFACE;
use php2rs_doctrine_data_fixtures::{AbstractLoader, FixtureInterface, Loader};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, register_class};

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

const FIXTURE_WITH_DEPENDENCY: &str =
    "Doctrine\\Tests\\Common\\DataFixtures\\FixtureWithDependency";
const FIXTURE_WITH_CONSTRUCTOR_ARGS: &str =
    "Doctrine\\Tests\\Common\\DataFixtures\\FixtureWithConstructorArgs";

/// `new FixtureWithDependency()`. The class it depends on is declared
/// without a constructor to call: that one needs an argument.
fn fixture_with_dependency() -> Arc<dyn FixtureInterface> {
    register();
    register_class(ClassInfo::class(FIXTURE_WITH_CONSTRUCTOR_ARGS).implements(FIXTURE_INTERFACE));
    EmptyFixture::dependent(FIXTURE_WITH_DEPENDENCY, &[FIXTURE_WITH_CONSTRUCTOR_ARGS])
}

struct FixtureWithConstructorArgs {
    required_argument: &'static str,
}

impl FixtureInterface for FixtureWithConstructorArgs {
    fn class(&self) -> &str {
        FIXTURE_WITH_CONSTRUCTOR_ARGS
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }
}

/// Test that an error is expected when adding a fixture which requires constructor arguments
#[test]
fn testAddFixtureWithDependencyError() {
    let error = Loader::new()
        .add_fixture(fixture_with_dependency())
        .unwrap_err();

    assert_eq!(error.class, "ArgumentCountError");
}

/// Test that a fixture dependency is not instantiated if it has already been added
#[test]
fn testAddFixtureWithDependencyPreLoaded() {
    let fixture_with_constructor = Arc::new(FixtureWithConstructorArgs {
        required_argument: "test",
    });
    let expected: [Arc<dyn FixtureInterface>; 2] =
        [fixture_with_constructor.clone(), fixture_with_dependency()];

    let mut loader = Loader::new();
    for fixture in &expected {
        loader.add_fixture(Arc::clone(fixture)).unwrap();
    }

    let fixtures = loader.get_fixtures().unwrap();
    assert_eq!(fixtures.len(), 2);
    for (fixture, expected) in fixtures.iter().zip(&expected) {
        assert!(Arc::ptr_eq(fixture, expected));
    }
    assert_eq!("test", fixture_with_constructor.required_argument);
}
