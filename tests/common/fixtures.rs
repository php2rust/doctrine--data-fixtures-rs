//! The fixtures of `TestFixtures`, and a fixture that does nothing, for the
//! many fixture classes the test files declare.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestFixtures/MyFixture1.php tests/Common/DataFixtures/TestFixtures/MyFixture2.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestFixtures/NotAFixture.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestFixtures/RoleFixture.php tests/Common/DataFixtures/TestFixtures/UserFixture.php

use std::path::PathBuf;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_data_fixtures::loader::{
    ABSTRACT_FIXTURE, FIXTURE_INTERFACE, FixtureFactory, SHARED_FIXTURE_INTERFACE, register_fixture,
};
use php2rs_doctrine_data_fixtures::{
    AbstractFixture, DependentFixtureInterface, FixtureInterface, OrderedFixtureInterface,
    SharedFixtureInterface,
};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, register_class};

use super::entities::{ROLE, new_user, role_named};
use super::set;

pub const MY_FIXTURE_1: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestFixtures\\MyFixture1";
pub const MY_FIXTURE_2: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestFixtures\\MyFixture2";
pub const NOT_A_FIXTURE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestFixtures\\NotAFixture";
const ROLE_FIXTURE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestFixtures\\RoleFixture";
const USER_FIXTURE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestFixtures\\UserFixture";

/// A fixture class whose `load()` does nothing.
#[derive(Debug, Clone, Default)]
pub struct EmptyFixture {
    pub class: &'static str,
    /// `getOrder()` of an `OrderedFixtureInterface`.
    pub order: Option<i64>,
    /// `getDependencies()` of a `DependentFixtureInterface`.
    pub dependencies: Option<&'static [&'static str]>,
}

impl EmptyFixture {
    pub fn plain(class: &'static str) -> Arc<dyn FixtureInterface> {
        Arc::new(Self {
            class,
            ..Self::default()
        })
    }

    pub fn ordered(class: &'static str, order: i64) -> Arc<dyn FixtureInterface> {
        Arc::new(Self {
            class,
            order: Some(order),
            dependencies: None,
        })
    }

    pub fn dependent(
        class: &'static str,
        dependencies: &'static [&'static str],
    ) -> Arc<dyn FixtureInterface> {
        Arc::new(Self {
            class,
            order: None,
            dependencies: Some(dependencies),
        })
    }
}

impl FixtureInterface for EmptyFixture {
    fn class(&self) -> &str {
        self.class
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }

    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        self.order.is_some().then_some(self as _)
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.dependencies.is_some().then_some(self as _)
    }
}

impl OrderedFixtureInterface for EmptyFixture {
    fn get_order(&self) -> i64 {
        self.order.unwrap()
    }
}

impl DependentFixtureInterface for EmptyFixture {
    fn get_dependencies(&self) -> Vec<String> {
        self.dependencies
            .unwrap()
            .iter()
            .map(|class| (*class).to_owned())
            .collect()
    }
}

/// `Doctrine\Tests\Common\DataFixtures\TestFixtures\RoleFixture`: its
/// repository is the one of an `AbstractFixture`.
#[derive(Default)]
pub struct RoleFixture(AbstractFixture);

impl FixtureInterface for RoleFixture {
    fn class(&self) -> &str {
        ROLE_FIXTURE
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            let admin_role = role_named("admin");
            manager.persist(&admin_role)?;
            self.0.add_reference("admin-role", &admin_role)?;
            manager.flush()
        })
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        Some(&self.0)
    }
}

/// `Doctrine\Tests\Common\DataFixtures\TestFixtures\UserFixture`.
#[derive(Default)]
pub struct UserFixture(AbstractFixture);

impl FixtureInterface for UserFixture {
    fn class(&self) -> &str {
        USER_FIXTURE
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            let admin = new_user();
            set(&admin, "id", 4);
            set(&admin, "code", "007");
            set(&admin, "email", "admin@example.com");
            // md5('secret')
            set(&admin, "password", "5ebe2294ecd0e0f08eab7690d2a6ee69");

            let role = self.0.get_reference("admin-role", ROLE).await?;
            set(&admin, "role", Value::Object(role));

            manager.persist(&admin)?;
            manager.flush()?;

            self.0.add_reference("admin", &admin)
        })
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        Some(&self.0)
    }
}

/// `__DIR__ . '/TestFixtures'`.
pub fn directory() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/TestFixtures"
    ))
}

/// Declares the classes of the files in [`directory`], once.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let class = |name: &str, file: &str| ClassInfo::class(name).file(directory().join(file));
        let classes: [(ClassInfo, FixtureFactory); 4] = [
            (
                class(MY_FIXTURE_1, "MyFixture1.php").implements(FIXTURE_INTERFACE),
                Arc::new(|| EmptyFixture::plain(MY_FIXTURE_1)),
            ),
            (
                class(MY_FIXTURE_2, "MyFixture2.php").implements(FIXTURE_INTERFACE),
                Arc::new(|| EmptyFixture::plain(MY_FIXTURE_2)),
            ),
            (
                class(ROLE_FIXTURE, "RoleFixture.php").implements(SHARED_FIXTURE_INTERFACE),
                Arc::new(|| Arc::new(RoleFixture::default())),
            ),
            (
                class(USER_FIXTURE, "UserFixture.php").extends(ABSTRACT_FIXTURE),
                Arc::new(|| Arc::new(UserFixture::default())),
            ),
        ];
        for (info, factory) in classes {
            assert!(register_fixture(info, factory));
        }
        assert!(register_class(class(NOT_A_FIXTURE, "NotAFixture.php")));
    });
}
