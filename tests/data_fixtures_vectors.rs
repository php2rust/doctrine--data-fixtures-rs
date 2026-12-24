//! Cases recorded from PHP by `oracle/recorders/data_fixtures.php`.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_data_fixtures::loader::{FIXTURE_INTERFACE, register_fixture};
use php2rs_doctrine_data_fixtures::purger::{OrmPurger, PurgeMode};
use php2rs_doctrine_data_fixtures::sorter::TopologicalSorter;
use php2rs_doctrine_data_fixtures::{
    AbstractLoader as _, AbstractReferenceRepository as _, DependentFixtureInterface,
    FixtureInterface, Loader, OrderedFixtureInterface, ProxyReferenceRepository,
    ReferenceRepository,
};
use php2rs_doctrine_orm::entity_manager_interface::{BoxFuture, object_manager_of};
use php2rs_doctrine_orm::mapping::ClassMetadata;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::php_reflection::ClassInfo;
use serde_json::{Value as Json, json};

use crate::common::entities::{EXCLUDED, INCLUDED, ROLE, TEST_ENTITIES, USER, role_named};
use crate::common::mocks::{MockClassMetadata, StubObjectManager};
use crate::common::{identity, sqlite_entity_manager, sqlite_entity_manager_for};

static DATA: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/data_fixtures.json")).unwrap());

fn list(value: &Json) -> &[Json] {
    value.as_array().unwrap()
}

fn text(value: &Json) -> &str {
    value.as_str().unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    list(value).iter().map(|v| text(v).to_owned()).collect()
}

/// `outcome()` of the recorder.
fn outcome(result: Result<Vec<String>, Thrown>) -> Json {
    match result {
        Ok(names) => json!(["ok", names]),
        Err(e) => json!([
            "throws",
            e.class,
            String::from_utf8_lossy(e.message.as_bytes())
        ]),
    }
}

/// `Fixture::$config` of the recorder: the order or the dependencies of the
/// fixture classes in the current case.
static CONFIG: Mutex<Json> = Mutex::new(Json::Null);

fn config() -> MutexGuard<'static, Json> {
    CONFIG.lock().unwrap()
}

/// `PlainN`, `OrderedN` or `DependentN`.
struct Fixture(String);

impl FixtureInterface for Fixture {
    fn class(&self) -> &str {
        &self.0
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }

    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        self.0.starts_with("Ordered").then_some(self as _)
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.0.starts_with("Dependent").then_some(self as _)
    }
}

impl OrderedFixtureInterface for Fixture {
    fn get_order(&self) -> i64 {
        config()[&self.0].as_i64().unwrap()
    }
}

impl DependentFixtureInterface for Fixture {
    fn get_dependencies(&self) -> Vec<String> {
        strings(&config()[&self.0])
    }
}

/// `getFixtures()` for plain, ordered and dependent fixtures.
#[test]
fn loader() {
    for kind in ["Plain", "Ordered", "Dependent"] {
        for number in 0..9 {
            let name = format!("{kind}{number}");
            let info = ClassInfo::class(&name).implements(FIXTURE_INTERFACE);
            let new = Arc::new(move || Arc::new(Fixture(name.clone())) as _);
            assert!(register_fixture(info, new));
        }
    }

    for (number, case) in list(&DATA["loader"]).iter().enumerate() {
        *config() = case[1].clone();
        let mut loader = Loader::new();
        let result = strings(&case[0])
            .into_iter()
            .try_for_each(|name| loader.add_fixture(Arc::new(Fixture(name))))
            .and_then(|()| loader.get_fixtures())
            .map(|fixtures| fixtures.iter().map(|f| f.class().to_owned()).collect());
        assert_eq!(case[2], outcome(result), "{number}: {case}");
    }
}

/// `TopologicalSorter::sort()` of random graphs.
#[test]
fn sorter() {
    for case in list(&DATA["sorter"]) {
        let mut sorter = TopologicalSorter::new(case[0].as_bool().unwrap());
        for number in 1..=case[1].as_i64().unwrap() {
            let name = number.to_string();
            let node = Arc::new(ClassMetadata::new(name.as_str(), None, None));
            sorter.add_node(&name, node);
        }

        let result = list(&case[2])
            .iter()
            .try_for_each(|edge| sorter.add_dependency(text(&edge[0]), text(&edge[1])))
            .and_then(|()| sorter.sort())
            .map(|nodes| nodes.iter().map(|node| node.read().name.clone()).collect());
        assert_eq!(case[3], outcome(result), "{case}");
    }
}

/// The SQL of an `ORMPurger`, in its order.
#[tokio::test]
async fn purge_statements() {
    for case in list(&DATA["purger"]) {
        let classes: &[&str] = match text(&case[0]) {
            "TestEntity" => &TEST_ENTITIES,
            _ => &[EXCLUDED, INCLUDED],
        };
        let em = sqlite_entity_manager_for(classes).await;
        if let Some(part) = case[3].as_str() {
            let part = part.to_owned();
            em.get_connection()
                .get_configuration()
                .set_schema_assets_filter(Arc::new(move |table| !table.contains(&part)));
        }

        let purger = OrmPurger::new(Some(Arc::clone(&em)), strings(&case[2]));
        purger.set_purge_mode(match case[1].as_i64().unwrap() {
            1 => PurgeMode::Delete,
            _ => PurgeMode::Truncate,
        });
        assert_eq!(case[4], outcome(purger.get_purge_statements(&em)), "{case}");
    }
}

/// `ProxyReferenceRepository::serialize()`, empty and with a numeric name.
#[tokio::test]
async fn proxy_serialize() {
    let em = sqlite_entity_manager().await;
    let repository = ProxyReferenceRepository::new(object_manager_of(em));
    let serialized = || {
        let data = repository.serialize().unwrap();
        String::from_utf8(data.as_bytes().to_vec()).unwrap()
    };
    assert_eq!(text(&DATA["proxy"][0]), serialized());

    for (name, id, class) in [("admin", 1, USER), ("12", 2, ROLE), ("role é", 3, ROLE)] {
        repository.set_reference_identity(name, Value::Array(identity(id)), class);
    }
    assert_eq!(text(&DATA["proxy"][1]), serialized());
}

/// A manager that is neither of the ORM nor of the ODM has no
/// `getUnitOfWork()`: PHP's `Error`.
#[test]
fn another_manager_has_no_unit_of_work() {
    let manager: Arc<dyn ObjectManager> = Arc::new(StubObjectManager {
        metadata: Some(Arc::new(MockClassMetadata {
            name: ROLE,
            ..MockClassMetadata::default()
        })),
    });
    let repository = ReferenceRepository::new(manager);
    let error = repository
        .set_reference("role", &role_named("admin"))
        .unwrap_err();
    assert_eq!("Error", error.class);
    assert_eq!(
        "Call to undefined method Doctrine\\Persistence\\ObjectManager::getUnitOfWork()",
        String::from_utf8_lossy(error.message.as_bytes())
    );
}
