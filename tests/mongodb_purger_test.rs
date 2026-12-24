//! Port of `MongoDBPurgerTest`, with tests of `MongoDBExecutor`, for which
//! upstream has none.
//!
//! They run on the server of `DOCTRINE_MONGODB_SERVER` and are skipped
//! without it, as upstream skips them without a server. Each test has a
//! database of its own, because the tests run at the same time.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Purger/MongoDBPurgerTest.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestDocument/Role.php

use std::env;
use std::pin::pin;
use std::sync::{Arc, Once};
use std::task::{Context, Poll, Waker};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor as _, MongoDbExecutor};
use php2rs_doctrine_data_fixtures::purger::{
    MongoDbPurgeMode, MongoDbPurger, PurgerInterface as _,
};
use php2rs_doctrine_data_fixtures::{
    AbstractFixture, AbstractReferenceRepository as _, FixtureInterface, ReferenceRepository,
    SharedFixtureInterface,
};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::mapping::driver::ClassNames;
use php2rs_doctrine_persistence::php_reflection::{
    ClassInfo, PropertyInfo, ReflectionClass, read_property, write_property,
};
use php2rust_doctrine_mongodb_odm::mapping::attribute_driver::AttributeDriver;
use php2rust_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, Field, Id, Index, register_attributes,
};
use php2rust_doctrine_mongodb_odm::{Configuration, DocumentManager, object};
use php2rust_mongodb::{Client, Collection};

const TEST_DOCUMENT_ROLE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestDocument\\Role";

fn register_documents() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        object::declare_class(
            ClassInfo::class(TEST_DOCUMENT_ROLE)
                .property(PropertyInfo::new("id"))
                .property(PropertyInfo::new("name")),
        );
        register_attributes(
            ClassAttributes::new(TEST_DOCUMENT_ROLE)
                .class(Document::default())
                .property("id", [Id::default().into()])
                .property(
                    "name",
                    [Field::typed("string").into(), Index::default().into()],
                ),
        );
    });
}

/// `getDocumentManager()`: `None` without a server.
fn document_manager(test: &str) -> Option<Arc<DocumentManager>> {
    let Some(uri) = env::var("DOCTRINE_MONGODB_SERVER")
        .ok()
        .filter(|uri| !uri.is_empty())
    else {
        eprintln!("{test} skipped: DOCTRINE_MONGODB_SERVER is not set");
        return None;
    };
    register_documents();

    let mut config = Configuration::new();
    config.set_proxy_dir("generate/proxies");
    config.set_proxy_namespace("Proxies");
    config.set_hydrator_dir("generate/hydrators");
    config.set_hydrator_namespace("Hydrators");
    config.set_metadata_driver_impl(Arc::new(AttributeDriver::with_class_locator(Arc::new(
        ClassNames::new([TEST_DOCUMENT_ROLE]),
    ))));
    config.set_use_native_lazy_object(true);
    config.set_default_db(&format!("data_fixtures_{test}"));

    let client = Client::new(Some(&uri), &PhpArray::new(), &PhpArray::new()).unwrap();
    Some(DocumentManager::create(Some(client), Some(config), None).unwrap())
}

/// `new Role()` with its name.
fn role(name: &str) -> Object {
    let role = ReflectionClass::new(TEST_DOCUMENT_ROLE)
        .unwrap()
        .new_instance_without_constructor()
        .unwrap();
    write_property(&*role, "name", Some(Value::string(name))).unwrap();
    role
}

fn property(object: &Object, name: &str) -> Value {
    read_property(&**object, name).unwrap().unwrap()
}

#[track_caller]
fn assert_index_count(expected_count: usize, collection: &Collection) {
    let indexes = collection.list_indexes(&PhpArray::new()).unwrap();
    assert_eq!(expected_count, indexes.len());
}

fn count_documents(collection: &Collection) -> i64 {
    collection
        .count_documents(&Value::Array(PhpArray::new()), &PhpArray::new())
        .unwrap()
}

#[test]
fn testPurgeWithDelete() {
    let Some(dm) = document_manager("testPurgeWithDelete") else {
        return;
    };
    let purger = MongoDbPurger::new(Some(dm));
    let dm = purger.get_object_manager().unwrap();
    purger.set_purge_mode(MongoDbPurgeMode::Delete);

    assert_eq!(MongoDbPurgeMode::Delete, purger.get_purge_mode());

    let collection = dm.get_document_collection(TEST_DOCUMENT_ROLE).unwrap();
    collection.drop(&PhpArray::new()).unwrap();

    assert_index_count(0, &collection);

    run(purger.purge()).unwrap();

    // Collection isn't created yet, so no indices should be present
    assert_index_count(0, &collection);

    dm.persist(&role("role")).unwrap();
    dm.flush().unwrap();

    // Only the _id_ index should be present after the document is created
    assert_index_count(1, &collection);

    run(purger.purge()).unwrap();

    // After purging, the collection should still exist, but the document should be deleted
    assert_index_count(1, &collection);
    assert_eq!(0, count_documents(&collection));
}

#[test]
fn testPurgeKeepsIndices() {
    let Some(dm) = document_manager("testPurgeKeepsIndices") else {
        return;
    };
    let purger = MongoDbPurger::new(Some(dm));
    let dm = purger.get_object_manager().unwrap();

    let collection = dm.get_document_collection(TEST_DOCUMENT_ROLE).unwrap();
    collection.drop(&PhpArray::new()).unwrap();

    assert_index_count(0, &collection);

    dm.persist(&role("role")).unwrap();
    dm.flush().unwrap();

    dm.get_schema_manager()
        .ensure_document_indexes(TEST_DOCUMENT_ROLE, None, None, false)
        .unwrap();
    assert_index_count(2, &collection);

    run(purger.purge()).unwrap();
    assert_index_count(2, &collection);
}

/// Runs a future that finishes at once: the ODM port's calls are
/// synchronous, and `MongoDB`'s driver refuses to block inside a Tokio
/// runtime.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the future waits"),
    }
}

/// Adds a reference before the flush: the listener stores its identity.
#[derive(Default)]
struct RoleFixture(AbstractFixture);

impl FixtureInterface for RoleFixture {
    fn class(&self) -> &'static str {
        "RoleFixture"
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            let admin = role("admin");
            self.0.add_reference("admin-role", &admin)?;
            manager.persist(&admin)?;
            manager.flush()
        })
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        Some(&self.0)
    }
}

/// The executor purges, loads and keeps the identities of the references;
/// after its `clear()`, a reference is a managed document again.
#[test]
fn executor_loads_fixtures_and_references() {
    let Some(dm) = document_manager("executor") else {
        return;
    };
    let collection = dm.get_document_collection(TEST_DOCUMENT_ROLE).unwrap();
    dm.persist(&role("old")).unwrap();
    dm.flush().unwrap();

    let purger = Arc::new(MongoDbPurger::new(None));
    let mut executor = MongoDbExecutor::new(Arc::clone(&dm), Some(purger));
    assert!(Arc::ptr_eq(&dm, executor.get_object_manager()));
    let fixtures: [Arc<dyn FixtureInterface>; 1] = [Arc::new(RoleFixture::default())];
    run(executor.execute(&fixtures, false)).unwrap();

    assert_eq!(1, count_documents(&collection), "the old role is purged");
    let references = executor.get_reference_repository();
    assert!(references.has_identity("admin-role", TEST_DOCUMENT_ROLE));
    let reference = run(references.get_reference("admin-role", TEST_DOCUMENT_ROLE)).unwrap();
    assert!(dm.contains(&reference));
    dm.initialize_object(&reference).unwrap();
    assert_eq!(Value::string("admin"), property(&reference, "name"));

    // A new repository gets the next references; appending does not purge.
    let manager: Arc<dyn ObjectManager> = dm;
    let repository = Arc::new(ReferenceRepository::new(manager));
    executor.set_reference_repository(repository.clone());
    run(executor.execute(&fixtures, true)).unwrap();
    assert_eq!(2, count_documents(&collection));
    assert!(repository.has_identity("admin-role", TEST_DOCUMENT_ROLE));
}

#[test]
fn purge_modes_are_a_backed_enum() {
    assert_eq!("drop", MongoDbPurger::new(None).get_purge_mode().value());
    assert_eq!(
        Some(MongoDbPurgeMode::Delete),
        MongoDbPurgeMode::try_from_value("delete")
    );
    assert_eq!(None, MongoDbPurgeMode::try_from_value("truncate"));
}

/// A purger without a document manager.
#[test]
fn purge_needs_a_document_manager() {
    let purger = MongoDbPurger::new(None);
    assert_eq!(
        "TypeError",
        purger.get_object_manager().err().unwrap().class
    );
    let error = run(purger.purge()).unwrap_err();
    assert_eq!("Error", error.class);
}
