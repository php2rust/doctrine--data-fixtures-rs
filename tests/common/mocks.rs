//! The mock objects of the tests: they count the calls.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/DryRunORMExecutorTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::purger::{OrmPurgerInterface, PurgerInterface};
use php2rs_doctrine_data_fixtures::{
    AbstractReferenceRepository, FixtureInterface, ReferenceRepository, SharedFixtureInterface,
};
use php2rs_doctrine_event_manager::{EventManager, EventManagerInterface};
use php2rs_doctrine_orm::decorator::EntityManagerDecorator;
use php2rs_doctrine_orm::entity_manager_interface::{
    BoxFuture, EntityManagerInterface, TransactionFunc, TransactionValue, entity_manager_of,
};
use php2rs_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rs_doctrine_persistence::php_reflection::ReflectionClass;
use php2rs_doctrine_persistence::{ObjectManager, ObjectRepository};

use super::{Em, same};

/// How often a method was called.
#[derive(Debug, Default)]
pub struct Calls(AtomicUsize);

impl Calls {
    pub fn add(&self) -> usize {
        self.0.fetch_add(1, Ordering::SeqCst)
    }

    pub fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

fn done<'a>() -> BoxFuture<'a, Result<(), Thrown>> {
    Box::pin(async { Ok(()) })
}

/// `createMock(FixtureInterface::class)`, or of `SharedFixtureInterface`.
#[derive(Default)]
pub struct MockFixture {
    /// The entity managers `load()` was called with.
    pub loaded_with: Mutex<Vec<Em>>,
    /// The `willThrowException()` of `load()`.
    pub throws: Option<Thrown>,
    /// Whether it is a `SharedFixtureInterface`.
    pub is_shared: bool,
    /// The repositories `setReferenceRepository()` was called with.
    pub repositories: Mutex<Vec<Arc<dyn AbstractReferenceRepository>>>,
}

impl MockFixture {
    /// `expects($this->once())->method('load')->with($em)`.
    pub fn assert_loaded_once_with(&self, em: &Em) {
        let loaded_with = self.loaded_with.lock().unwrap().clone();
        assert_eq!(loaded_with.len(), 1);
        assert!(same(&loaded_with[0], em));
    }
}

impl FixtureInterface for MockFixture {
    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        let em = entity_manager_of(Arc::clone(manager)).unwrap();
        self.loaded_with.lock().unwrap().push(em);
        let result = self.throws.clone().map_or(Ok(()), Err);
        Box::pin(async { result })
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        self.is_shared.then_some(self as _)
    }
}

impl SharedFixtureInterface for MockFixture {
    fn set_reference_repository(&self, repository: Arc<dyn AbstractReferenceRepository>) {
        self.repositories.lock().unwrap().push(repository);
    }
}

/// `createMock(ORMPurgerInterface::class)`.
#[derive(Default)]
pub struct MockPurger {
    pub purge: Calls,
    /// The entity managers `setEntityManager()` was called with.
    pub entity_managers: Mutex<Vec<Em>>,
}

impl MockPurger {
    /// `expects($this->once())->method('setEntityManager')->with($em)`.
    pub fn assert_set_once_with(&self, em: &Em) {
        let entity_managers = self.entity_managers.lock().unwrap().clone();
        assert_eq!(entity_managers.len(), 1);
        assert!(same(&entity_managers[0], em));
    }
}

impl PurgerInterface for MockPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        self.purge.add();
        done()
    }
}

impl OrmPurgerInterface for MockPurger {
    fn set_entity_manager(&self, em: Em) {
        self.entity_managers.lock().unwrap().push(em);
    }
}

/// `createMock(EntityManagerInterface::class)`, and the
/// `EntityManager` with some mocked methods of `DryRunORMExecutorTest`.
pub struct MockEntityManager {
    wrapped: Em,
    event_manager: Arc<dyn EventManagerInterface>,
    pub begin_transaction: Calls,
    pub flush: Calls,
    pub rollback: Calls,
    pub close: Calls,
    pub wrap_in_transaction: Calls,
}

impl MockEntityManager {
    pub fn new(wrapped: Em) -> Self {
        Self {
            wrapped,
            event_manager: Arc::new(EventManager::new()),
            begin_transaction: Calls::default(),
            flush: Calls::default(),
            rollback: Calls::default(),
            close: Calls::default(),
            wrap_in_transaction: Calls::default(),
        }
    }
}

impl EntityManagerDecorator for MockEntityManager {
    fn wrapped(&self) -> &Arc<dyn EntityManagerInterface> {
        &self.wrapped
    }

    fn get_event_manager(&self) -> Arc<dyn EventManagerInterface> {
        Arc::clone(&self.event_manager)
    }

    fn begin_transaction(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        self.begin_transaction.add();
        done()
    }

    fn flush(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        self.flush.add();
        done()
    }

    fn rollback(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        self.rollback.add();
        done()
    }

    fn close(&self) {
        self.close.add();
    }

    /// A mocked method does not run the function.
    fn wrap_in_transaction_boxed<'a>(
        &'a self,
        _func: TransactionFunc<'a>,
    ) -> BoxFuture<'a, Result<TransactionValue, Thrown>> {
        self.wrap_in_transaction.add();
        Box::pin(async { Ok(Box::new(()) as TransactionValue) })
    }
}

/// A mocked `ReferenceRepository` (or `ProxyReferenceRepository`) of
/// `testReferenceIdentityPopulation()`.
pub struct MockReferenceRepository {
    repository: ReferenceRepository,
    /// The names given to `addReference()`.
    pub add_reference: Mutex<Vec<String>>,
    pub get_reference_names: Calls,
    /// The arguments given to `setReferenceIdentity()`.
    pub set_reference_identity: Mutex<Vec<(String, Value)>>,
}

impl MockReferenceRepository {
    pub fn new(manager: Arc<dyn ObjectManager>) -> Self {
        Self {
            repository: ReferenceRepository::new(manager),
            add_reference: Mutex::default(),
            get_reference_names: Calls::default(),
            set_reference_identity: Mutex::default(),
        }
    }
}

impl AbstractReferenceRepository for MockReferenceRepository {
    fn repository(&self) -> &ReferenceRepository {
        &self.repository
    }

    fn add_reference(&self, name: &str, _object: &Object) -> Result<(), Thrown> {
        self.add_reference.lock().unwrap().push(name.to_owned());
        Ok(())
    }

    fn get_reference_names(&self, _reference: &Object) -> Result<Vec<String>, Thrown> {
        self.get_reference_names.add();
        Ok(vec!["admin-role".to_owned()])
    }

    fn set_reference_identity(&self, name: &str, identity: Value, _class: &str) {
        self.set_reference_identity
            .lock()
            .unwrap()
            .push((name.to_owned(), identity));
    }
}

/// `createStub(ObjectManager::class)`; `metadata` is the
/// `willReturn($classMetadata)` of `getClassMetadata()`.
#[derive(Default)]
pub struct StubObjectManager {
    pub metadata: Option<Arc<MockClassMetadata>>,
}

fn no_stub() -> Thrown {
    Thrown::new("LogicException", "the stub returns nothing here", 0)
}

impl ObjectManager for StubObjectManager {
    fn find(&self, _class_name: &str, _id: &Value) -> Result<Option<Object>, Thrown> {
        Ok(None)
    }

    fn persist(&self, _object: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn remove(&self, _object: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn clear(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn detach(&self, _object: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn refresh(&self, _object: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn flush(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn get_repository(&self, _class_name: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        Err(no_stub())
    }

    fn get_class_metadata(&self, _class_name: &str) -> Result<Arc<dyn ClassMetadata>, Thrown> {
        let metadata = self.metadata.clone().ok_or_else(no_stub)?;
        Ok(metadata)
    }

    fn get_metadata_factory(&self) -> Arc<dyn ClassMetadataFactory> {
        unreachable!("no test calls it")
    }

    fn initialize_object(&self, _obj: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn is_uninitialized_object(&self, _value: &Value) -> bool {
        false
    }

    fn contains(&self, _object: &Object) -> bool {
        false
    }
}

/// `createMock(ClassMetadata::class)`.
#[derive(Debug, Default)]
pub struct MockClassMetadata {
    pub name: &'static str,
    pub get_name: Calls,
    pub identifier_values: PhpArray,
    pub get_identifier_values: Calls,
}

impl ClassMetadata for MockClassMetadata {
    fn get_name(&self) -> String {
        self.get_name.add();
        self.name.to_owned()
    }

    fn get_identifier(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_reflection_class(&self) -> Result<ReflectionClass, Thrown> {
        Err(no_stub())
    }

    fn is_identifier(&self, _field_name: &str) -> bool {
        false
    }

    fn has_field(&self, _field_name: &str) -> bool {
        false
    }

    fn has_association(&self, _field_name: &str) -> bool {
        false
    }

    fn is_single_valued_association(&self, _field_name: &str) -> bool {
        false
    }

    fn is_collection_valued_association(&self, _field_name: &str) -> bool {
        false
    }

    fn get_field_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_identifier_field_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_association_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_type_of_field(&self, _field_name: &str) -> Result<Option<String>, Thrown> {
        Ok(None)
    }

    fn get_association_target_class(&self, _assoc_name: &str) -> Result<Option<String>, Thrown> {
        Ok(None)
    }

    fn is_association_inverse_side(&self, _assoc_name: &str) -> bool {
        false
    }

    fn get_association_mapped_by_target_field(&self, _assoc_name: &str) -> Result<String, Thrown> {
        Ok(String::new())
    }

    fn get_identifier_values(&self, _object: &Object) -> Result<PhpArray, Thrown> {
        self.get_identifier_values.add();
        Ok(self.identifier_values.clone())
    }
}
