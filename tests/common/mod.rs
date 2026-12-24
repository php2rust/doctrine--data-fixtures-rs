//! `BaseTestCase`: an entity manager on an in-memory `SQLite` database, and
//! the objects the tests share.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/BaseTestCase.php

pub mod entities;
pub mod fixtures;
pub mod mocks;
pub mod uuid;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_doctrine_dbal::{DriverManager, ParameterTypes};
use php2rs_doctrine_orm::collection_object::downcast;
use php2rs_doctrine_orm::configuration::Configuration;
use php2rs_doctrine_orm::entity_manager::EntityManager;
use php2rs_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rs_doctrine_orm::mapping::driver::AttributeDriver;
use php2rs_doctrine_orm::mapping::driver::attribute_driver::Paths;
use php2rs_doctrine_orm::object::EntityObject;
use php2rs_doctrine_orm::tools::SchemaTool;
use php2rs_doctrine_persistence::mapping::driver::{ClassLocator, ClassNames};

pub type Em = Arc<dyn EntityManagerInterface>;

/// `getMockSqliteEntityManager()`: the entities of `TestEntity`.
pub async fn sqlite_entity_manager() -> Em {
    sqlite_entity_manager_for(&entities::TEST_ENTITIES).await
}

/// `getMockSqliteEntityManager($fixtureSet)`: the classes stand for the
/// files of the directory.
pub async fn sqlite_entity_manager_for(classes: &[&str]) -> Em {
    entities::register();
    uuid::register_type();

    let locator: Arc<dyn ClassLocator> = Arc::new(ClassNames::new(classes.iter().copied()));
    let config = Configuration::new();
    config.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Paths::Locator(locator), true).unwrap(),
    ));
    config.enable_native_lazy_objects(true).unwrap();

    let mut params = PhpArray::new();
    params.insert("driver", Value::string("sqlite3"));
    params.insert("memory", Value::Bool(true));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    connection
        .execute_statement(
            "ATTACH DATABASE ':memory:' AS readers",
            &PhpArray::new(),
            &ParameterTypes::default(),
        )
        .await
        .unwrap();
    EntityManager::create(connection, config, None).unwrap()
}

/// `$schemaTool->dropSchema([]); $schemaTool->createSchema([...])`.
pub async fn create_schema(em: &Em, classes: &[&str]) {
    let metadata: Vec<_> = classes
        .iter()
        .map(|class| em.get_class_metadata(class).unwrap())
        .collect();
    let schema_tool = SchemaTool::new(em);
    schema_tool.drop_schema(&[]).await.unwrap();
    schema_tool.create_schema(&metadata).await.unwrap();
}

/// `new $class()` without a constructor body.
pub fn new_object(class: &str) -> Object {
    entities::register();
    EntityObject::object(class).unwrap()
}

/// `$object->$name = $value`, as the setters do.
pub fn set(object: &Object, name: &str, value: impl Into<Value>) {
    let entity = downcast::<EntityObject>(object).unwrap();
    assert!(entity.assign(name, value.into()).unwrap());
}

/// `$object->$name`, as the getters return it.
pub fn get(object: &Object, name: &str) -> Value {
    let entity = downcast::<EntityObject>(object).unwrap();
    entity.read(name).unwrap().unwrap_or(Value::Null)
}

/// `(new ReflectionClass($object))->isUninitializedLazyObject($object)`.
pub fn is_proxy(object: &Object) -> bool {
    downcast::<EntityObject>(object)
        .unwrap()
        .is_uninitialized_lazy_object()
}

/// Whether two `Arc`s are one PHP object.
pub fn same<T: ?Sized, U: ?Sized>(a: &Arc<T>, b: &Arc<U>) -> bool {
    Arc::as_ptr(a).cast::<()>() == Arc::as_ptr(b).cast::<()>()
}

/// `$array[$key]` as an array; an empty one when there is none.
pub fn names(array: &PhpArray, class: &str) -> PhpArray {
    match array.get(&class.into()) {
        Some(Value::Array(names)) => names.clone(),
        _ => PhpArray::new(),
    }
}

/// `['id' => $id]`.
pub fn identity(id: i64) -> PhpArray {
    let mut identity = PhpArray::new();
    identity.insert("id", Value::Int(id));
    identity
}

/// `expectException()` with `expectExceptionMessage()`.
pub fn assert_thrown<T>(result: Result<T, Thrown>, class: &str, message: &str) {
    let thrown = result.err().unwrap();
    assert_eq!(thrown.class, class);
    let text = String::from_utf8_lossy(thrown.message.as_bytes()).into_owned();
    assert!(text.contains(message), "{text}");
}
