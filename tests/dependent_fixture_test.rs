//! The fixture classes are not declared in the class table, so
//! `addFixture()` does not add a dependency by itself: upstream's
//! assertions hold with both.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/DependentFixtureTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, error_handler};
use php2rs_doctrine_data_fixtures::exception::CIRCULAR_REFERENCE_EXCEPTION;
use php2rs_doctrine_data_fixtures::{AbstractLoader, FixtureInterface, Loader};

use crate::common::assert_thrown;
use crate::common::fixtures::EmptyFixture;

const BASE_PARENT: &str = "Doctrine\\Tests\\Common\\DataFixtures\\BaseParentFixture1";
const DEPENDENT_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\DependentFixture1";
const DEPENDENT_2: &str = "Doctrine\\Tests\\Common\\DataFixtures\\DependentFixture2";
const DEPENDENT_3: &str = "Doctrine\\Tests\\Common\\DataFixtures\\DependentFixture3";
const COUNTRY: &str = "Doctrine\\Tests\\Common\\DataFixtures\\CountryFixture";
const STATE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\StateFixture";
const ADDRESS: &str = "Doctrine\\Tests\\Common\\DataFixtures\\AddressFixture";
const CONTACT_METHOD: &str = "Doctrine\\Tests\\Common\\DataFixtures\\ContactMethodFixture";
const CONTACT: &str = "Doctrine\\Tests\\Common\\DataFixtures\\ContactFixture";
const CIRCULAR_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\CircularReferenceFixture";
const CIRCULAR_2: &str = "Doctrine\\Tests\\Common\\DataFixtures\\CircularReferenceFixture2";
const CIRCULAR_3: &str = "Doctrine\\Tests\\Common\\DataFixtures\\CircularReferenceFixture3";
const ITSELF: &str = "Doctrine\\Tests\\Common\\DataFixtures\\FixtureWithItselfAsParent";
const UNEXISTENT: &str = "Doctrine\\Tests\\Common\\DataFixtures\\FixtureWithUnexistentDependency";
const ON_ORDERED: &str = "Doctrine\\Tests\\Common\\DataFixtures\\DependingOnOrderedFixture";
const ORDERED_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedByNumberFixture1";
const ORDERED_2: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedByNumberFixture2";
const ORDERED_3: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedByNumberFixture3";

/// `new $class()` of the test file's fixture classes.
fn fixture(class: &'static str) -> Arc<dyn FixtureInterface> {
    let dependencies: &[&str] = match class {
        BASE_PARENT => return EmptyFixture::plain(class),
        ORDERED_1 => return EmptyFixture::ordered(class, 1),
        ORDERED_2 => return EmptyFixture::ordered(class, 5),
        ORDERED_3 => return EmptyFixture::ordered(class, 10),
        DEPENDENT_1 | COUNTRY | CONTACT_METHOD => &[BASE_PARENT],
        DEPENDENT_2 => &[DEPENDENT_1],
        DEPENDENT_3 => &[DEPENDENT_2],
        STATE => &[BASE_PARENT, COUNTRY],
        ADDRESS => &[BASE_PARENT, COUNTRY, STATE],
        CONTACT => &[ADDRESS, CONTACT_METHOD],
        CIRCULAR_1 => &[CIRCULAR_3],
        CIRCULAR_2 => &[CIRCULAR_1],
        CIRCULAR_3 => &[CIRCULAR_2],
        ITSELF => &[ITSELF],
        UNEXISTENT => &["UnexistentDependency"],
        ON_ORDERED => &[ORDERED_2],
        _ => panic!("no fixture class {class}"),
    };
    EmptyFixture::dependent(class, dependencies)
}

/// A loader with a fixture of each class.
fn loader(classes: &[&'static str]) -> Loader {
    let mut loader = Loader::new();
    for class in classes {
        loader.add_fixture(fixture(class)).unwrap();
    }
    loader
}

/// The classes of `$loader->getFixtures()`.
fn ordered_classes(loader: &Loader) -> Result<Vec<String>, Thrown> {
    let fixtures = loader.get_fixtures()?;
    Ok(fixtures.iter().map(|f| f.class().to_owned()).collect())
}

#[test]
fn testOrderFixturesByDependenciesOrderClassesWithASingleParent() {
    let loader = loader(&[DEPENDENT_3, DEPENDENT_1, DEPENDENT_2, BASE_PARENT]);

    assert_eq!(
        ordered_classes(&loader).unwrap(),
        [BASE_PARENT, DEPENDENT_1, DEPENDENT_2, DEPENDENT_3]
    );
}

#[test]
fn testOrderFixturesByDependenciesOrderClassesWithAMultipleParents() {
    let loader = loader(&[
        ADDRESS,
        CONTACT_METHOD,
        CONTACT,
        BASE_PARENT,
        COUNTRY,
        STATE,
    ]);

    let ordered = ordered_classes(&loader).unwrap();

    assert_eq!(ordered.len(), 6);

    let order = |class: &str| ordered.iter().position(|c| c == class).unwrap();

    // Order of fixtures is not exact. We need to test, however, that dependencies are
    // indeed satisfied

    // BaseParentFixture1 has no dependencies, so it will always be first in this case
    assert_eq!(order(BASE_PARENT), 0);

    assert!(order(CONTACT) > order(CONTACT_METHOD));
    assert!(order(CONTACT) > order(ADDRESS));
    assert!(order(CONTACT) > order(COUNTRY));
    assert!(order(CONTACT) > order(STATE));

    assert!(order(ADDRESS) > order(STATE));
    assert!(order(ADDRESS) > order(COUNTRY));
}

#[test]
fn testOrderFixturesByDependenciesCircularReferencesMakeMethodThrowCircularReferenceException() {
    let loader = loader(&[CIRCULAR_3, CIRCULAR_1, CIRCULAR_2]);

    assert_thrown(
        ordered_classes(&loader),
        CIRCULAR_REFERENCE_EXCEPTION,
        &format!(
            "Classes \"{CIRCULAR_3},{CIRCULAR_1},{CIRCULAR_2}\" have produced a CircularReferenceException."
        ),
    );
}

#[test]
fn testOrderFixturesByDependenciesFixturesCantHaveItselfAsParent() {
    let loader = loader(&[ITSELF]);

    assert_thrown(
        ordered_classes(&loader),
        "InvalidArgumentException",
        &format!("Class \"{ITSELF}\" can't have itself as a dependency"),
    );
}

#[test]
fn testInCaseThereAreFixturesOrderedByNumberAndByDependenciesBothOrdersAreExecuted() {
    let loader = loader(&[
        ORDERED_1,
        ORDERED_3,
        ORDERED_2,
        DEPENDENT_3,
        DEPENDENT_1,
        DEPENDENT_2,
        BASE_PARENT,
    ]);

    assert_eq!(
        ordered_classes(&loader).unwrap(),
        [
            ORDERED_1,
            ORDERED_2,
            ORDERED_3,
            BASE_PARENT,
            DEPENDENT_1,
            DEPENDENT_2,
            DEPENDENT_3
        ]
    );
}

#[test]
fn testInCaseAFixtureHasAnUnexistentDependencyOrIfItWasntLoadedThrowsException() {
    let loader = loader(&[UNEXISTENT]);

    assert_thrown(
        ordered_classes(&loader),
        "RuntimeException",
        "Fixture \"UnexistentDependency\" was declared as a dependency, but it should be added in fixture loader first.",
    );
}

#[test]
fn testInCaseGetFixturesReturnsDifferentResultsEachTime() {
    let loader = loader(&[DEPENDENT_1, BASE_PARENT]);

    // Intentionally calling getFixtures() twice
    loader.get_fixtures().unwrap();

    assert_eq!(
        ordered_classes(&loader).unwrap(),
        [BASE_PARENT, DEPENDENT_1]
    );
}

#[test]
fn testOrderFixturesDependingOnOrderedFixture() {
    let (ordered, errors) = error_handler::collect(|| {
        ordered_classes(&loader(&[ON_ORDERED, ORDERED_1, ORDERED_2])).unwrap()
    });

    assert_eq!(errors.len(), 0);
    assert_eq!(ordered, [ORDERED_1, ORDERED_2, ON_ORDERED]);
}
