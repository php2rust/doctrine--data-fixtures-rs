//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/OrderedFixtureTest.php

use php2rust_doctrine_data_fixtures::{AbstractLoader, Loader};

use crate::common::fixtures::EmptyFixture;

const ORDERED_FIXTURE_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedFixture1";
const ORDERED_FIXTURE_2: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedFixture2";
const ORDERED_FIXTURE_3: &str = "Doctrine\\Tests\\Common\\DataFixtures\\OrderedFixture3";
const BASE_FIXTURE_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\BaseFixture1";

#[test]
fn testFixtureOrder() {
    let mut loader = Loader::new();
    for fixture in [
        EmptyFixture::ordered(ORDERED_FIXTURE_1, 5),
        EmptyFixture::ordered(ORDERED_FIXTURE_2, 2),
        EmptyFixture::ordered(ORDERED_FIXTURE_3, 8),
        EmptyFixture::plain(BASE_FIXTURE_1),
    ] {
        loader.add_fixture(fixture).unwrap();
    }

    let ordered_fixtures = loader.get_fixtures().unwrap();
    let classes: Vec<&str> = ordered_fixtures.iter().map(|f| f.class()).collect();

    assert_eq!(
        classes,
        [
            BASE_FIXTURE_1,
            ORDERED_FIXTURE_2,
            ORDERED_FIXTURE_1,
            ORDERED_FIXTURE_3
        ]
    );
}
