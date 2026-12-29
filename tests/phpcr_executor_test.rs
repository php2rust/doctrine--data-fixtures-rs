//! Port of `PHPCRExecutorTest`, with a comparison of `PHPCRExecutor`,
//! `PHPCRPurger` and the references with PHP
//! (`oracle/recorders/phpcr.php`).
//!
//! Upstream mocks the document manager and gives the mock a method
//! `transactional()`. Here the manager is a real one on Jackalope, and
//! `transactional()` belongs to [`Transactional`], which counts its calls.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/PHPCRExecutorTest.php tests/Mock/PHPCRDocumentManager.php

use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::executor::{
    AbstractExecutor as _, PhpcrExecutor, TransactionalFunc, TransactionalInterface,
};
use php2rs_doctrine_data_fixtures::purger::{PhpcrPurger, PhpcrPurgerInterface, PurgerInterface};
use php2rs_doctrine_data_fixtures::{AbstractFixture, FixtureInterface, SharedFixtureInterface};
use php2rs_doctrine_dbal::DriverManager;
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::mapping::driver::{ClassLocator, ClassNames};
use php2rs_doctrine_phpcr_odm::document::Folder;
use php2rs_doctrine_phpcr_odm::mapping::driver::AttributeDriver;
use php2rs_doctrine_phpcr_odm::{
    Configuration, DocumentManager, DocumentManagerInterface, NodeTypeRegistrator,
    document_manager_of,
};
use php2rs_jackalope_jackalope_doctrine_dbal::{
    Parameters, RepositoryFactoryDoctrineDbal, RepositorySchema, RepositorySchemaOptions,
};
use php2rs_phpcr_phpcr::{
    CredentialsInterface, RepositoryFactoryInterface as _, SimpleCredentials,
};
use serde_json::{Value as Json, json};

use crate::common::mocks::Calls;
use crate::common::same;

const FOLDER: &str = "Doctrine\\ODM\\PHPCR\\Document\\Folder";

type Dm = Arc<dyn DocumentManagerInterface>;

/// `getDocumentManager()`: a real manager, on `SQLite` in memory.
fn document_manager() -> Dm {
    let params = PhpArray::from_iter([
        ("driver", Value::from("pdo_sqlite")),
        ("memory", Value::Bool(true)),
    ]);
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    let options = RepositorySchemaOptions::default();
    let schema = RepositorySchema::new(options, Some(Arc::clone(&connection))).unwrap();
    schema.reset().unwrap();
    let parameters = PhpArray::from(Parameters::new(connection));
    let repository = RepositoryFactoryDoctrineDbal
        .get_repository(Some(&parameters))
        .unwrap()
        .unwrap();
    let credentials: Arc<dyn CredentialsInterface> = Arc::new(SimpleCredentials::new("admin", ""));
    let session = repository
        .login(Some(&credentials), Some("default"))
        .unwrap();
    NodeTypeRegistrator.register_node_types(&*session).unwrap();

    let config = Configuration::new();
    let driver = AttributeDriver::new(Arc::new(ClassNames::new([FOLDER])) as Arc<dyn ClassLocator>);
    config.set_metadata_driver_impl(Arc::new(driver), true);
    DocumentManager::create(session, Some(Arc::new(config)), None).unwrap()
}

/// The method that upstream's mock adds to the document manager.
struct Transactional {
    dm: Dm,
    calls: Calls,
    throws: Option<Thrown>,
}

impl Transactional {
    fn new(dm: &Dm, throws: Option<Thrown>) -> Arc<Self> {
        Arc::new(Self {
            dm: Arc::clone(dm),
            calls: Calls::default(),
            throws,
        })
    }
}

impl TransactionalInterface for Transactional {
    fn transactional<'a>(
        &'a self,
        func: TransactionalFunc<'a>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        self.calls.add();
        if let Some(error) = self.throws.clone() {
            return Box::pin(async { Err(error) });
        }
        func(Arc::clone(&self.dm) as _)
    }
}

/// `createMock(PHPCRPurgerInterface::class)`.
#[derive(Default)]
struct MockPurger(Calls);

impl PurgerInterface for MockPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        self.0.add();
        Box::pin(async { Ok(()) })
    }
}

impl PhpcrPurgerInterface for MockPurger {
    fn set_document_manager(&self, _dm: Dm) {}
}

/// `createMock(FixtureInterface::class)`.
#[derive(Default)]
struct MockFixture(Mutex<Vec<Arc<dyn ObjectManager>>>);

impl MockFixture {
    /// `expects($this->once())->method('load')->with($dm)`.
    fn assert_loaded_once_with(&self, dm: &Dm) {
        let managers = self.0.lock().unwrap().clone();
        assert_eq!(1, managers.len());
        assert!(same(&managers[0], dm));
    }
}

impl FixtureInterface for MockFixture {
    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        // A PHPCR fixture gets at the methods of the document manager.
        let dm = document_manager_of(Arc::clone(manager)).unwrap();
        assert!(same(manager, &dm));
        self.0.lock().unwrap().push(Arc::clone(manager));
        Box::pin(async { Ok(()) })
    }
}

/// `[$fixture]`.
fn list(fixture: &Arc<MockFixture>) -> [Arc<dyn FixtureInterface>; 1] {
    [Arc::clone(fixture) as _]
}

/// Runs a future that finishes at once: the calls of PHPCR are synchronous.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the future waits"),
    }
}

#[test]
fn testExecuteSingleFixtureWithNoPurge() {
    let dm = document_manager();
    let transactional = Transactional::new(&dm, None);
    let executor =
        PhpcrExecutor::new(Arc::clone(&dm), None).with_transactional(transactional.clone());
    let fixture = Arc::new(MockFixture::default());

    run(executor.execute(&list(&fixture), true)).unwrap();

    fixture.assert_loaded_once_with(&dm);
    assert_eq!(1, transactional.calls.count());
}

#[test]
fn testExecuteMultipleFixturesWithNoPurge() {
    let dm = document_manager();
    let transactional = Transactional::new(&dm, None);
    let executor =
        PhpcrExecutor::new(Arc::clone(&dm), None).with_transactional(transactional.clone());
    let fixture1 = Arc::new(MockFixture::default());
    let fixture2 = Arc::new(MockFixture::default());

    run(executor.execute(&[fixture1.clone(), fixture2.clone()], true)).unwrap();

    fixture1.assert_loaded_once_with(&dm);
    fixture2.assert_loaded_once_with(&dm);
    assert_eq!(1, transactional.calls.count());
}

#[test]
fn testExecuteFixtureWithPurge() {
    let dm = document_manager();
    let purger = Arc::new(MockPurger::default());
    let transactional = Transactional::new(&dm, None);
    let executor = PhpcrExecutor::new(Arc::clone(&dm), Some(purger.clone()))
        .with_transactional(transactional.clone());
    let fixture = Arc::new(MockFixture::default());

    run(executor.execute(&list(&fixture), false)).unwrap();

    fixture.assert_loaded_once_with(&dm);
    assert_eq!(1, transactional.calls.count());
    assert_eq!(1, purger.0.count());
}

#[test]
fn testExecuteFixtureWithoutPurge() {
    let dm = document_manager();
    let purger = Arc::new(MockPurger::default());
    let transactional = Transactional::new(&dm, None);
    let executor = PhpcrExecutor::new(Arc::clone(&dm), Some(purger.clone()))
        .with_transactional(transactional.clone());
    let fixture = Arc::new(MockFixture::default());

    run(executor.execute(&list(&fixture), true)).unwrap();

    fixture.assert_loaded_once_with(&dm);
    assert_eq!(1, transactional.calls.count());
    assert_eq!(0, purger.0.count());
}

#[test]
fn testFailedTransactionalStopsPurgingAndFixtureLoading() {
    let dm = document_manager();
    let purger = Arc::new(MockPurger::default());
    let exception = Thrown::new("Exception", "the transaction fails", 0);
    let transactional = Transactional::new(&dm, Some(exception.clone()));
    let executor =
        PhpcrExecutor::new(dm, Some(purger.clone())).with_transactional(transactional.clone());
    let fixture = Arc::new(MockFixture::default());

    let caught_exception = run(executor.execute(&list(&fixture), true)).unwrap_err();

    assert_eq!(exception.class, caught_exception.class);
    assert_eq!(exception.message, caught_exception.message);
    assert_eq!(1, transactional.calls.count());
    assert!(fixture.0.lock().unwrap().is_empty());
    assert_eq!(0, purger.0.count());
}

/// Stores a folder, with a reference before and one after the flush.
struct FolderFixture {
    references: AbstractFixture,
    name: &'static str,
}

impl FixtureInterface for FolderFixture {
    fn class(&self) -> &'static str {
        "FolderFixture"
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            let folder = folder(self.name)?;
            let before = format!("{}-before", self.name);
            self.references.add_reference(&before, &folder)?;
            manager.persist(&folder)?;
            manager.flush()?;
            let after = format!("{}-after", self.name);
            self.references.set_reference(&after, &folder)
        })
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        Some(&self.references)
    }
}

fn folder(name: &str) -> Result<Object, Thrown> {
    let folder = Folder::new()?;
    folder.as_file().set_id(&format!("/{name}"))?;
    Ok(Arc::clone(folder.object()))
}

fn folder_fixture(name: &'static str) -> Arc<dyn FixtureInterface> {
    Arc::new(FolderFixture {
        references: AbstractFixture::default(),
        name,
    })
}

fn error_of(error: &Thrown) -> Json {
    json!([error.class, error.message.to_string_lossy()])
}

/// The names of the nodes below the root, without those of the system.
fn nodes(dm: &Dm) -> Vec<String> {
    let root = dm.get_phpcr_session().get_root_node().unwrap();
    let names = root.get_node_names(None, None).unwrap();
    names
        .into_iter()
        .map(|name| name.unwrap())
        .filter(|name| !name.starts_with("jcr:"))
        .collect()
}

/// `oracle/recorders/phpcr.php`, in the same order.
#[test]
fn the_port_answers_as_php() {
    let mut answers = Vec::new();
    let dm = document_manager();
    dm.persist(&folder("old").unwrap()).unwrap();
    dm.flush().unwrap();
    dm.clear().unwrap();
    answers.push(json!(["nodes", nodes(&dm)]));

    let purger = Arc::new(PhpcrPurger::new(None));
    answers.push(json!([
        "manager of the purger",
        purger.get_object_manager().is_some()
    ]));
    let error = run(purger.purge()).unwrap_err();
    answers.push(json!(["purge without a manager", error_of(&error)]));

    let executor = PhpcrExecutor::new(Arc::clone(&dm), None);
    let error = run(executor.execute(&[], false)).unwrap_err();
    answers.push(json!(["execute without a purger", error_of(&error)]));

    let executor = PhpcrExecutor::new(Arc::clone(&dm), Some(Arc::clone(&purger) as _));
    let of_purger = purger.get_object_manager().unwrap();
    answers.push(json!(["same manager", same(&of_purger, &dm)]));
    assert!(same(executor.get_object_manager(), &dm));

    run(executor.execute(&[folder_fixture("first")], false)).unwrap();
    answers.push(json!(["nodes after the purge", nodes(&dm)]));
    run(executor.execute(&[folder_fixture("second")], true)).unwrap();
    answers.push(json!(["nodes after append", nodes(&dm)]));

    let references = executor.get_reference_repository();
    for name in [
        "first-before",
        "first-after",
        "second-before",
        "second-after",
    ] {
        let identities = references.get_identities_by_class();
        let identity = match identities.get(&FOLDER.into()) {
            Some(Value::Array(names)) => names.get(&name.into()).cloned(),
            _ => None,
        };
        let identity = identity.map(|identity| {
            identity
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        });
        answers.push(json!([
            name,
            references.has_identity(name, FOLDER),
            identity
        ]));
        let reference = run(references.get_reference(name, FOLDER)).unwrap();
        let id = Folder::of(&reference).unwrap().as_file().get_id();
        answers.push(json!([
            "reference",
            dm.contains(&reference),
            id.map_err(|error| error.class)
        ]));
    }

    let recorded: Json = serde_json::from_str(include_str!("data/phpcr.json")).unwrap();
    for (ours, theirs) in answers.iter().zip(recorded.as_array().unwrap()) {
        assert_eq!(theirs, ours);
    }
    assert_eq!(recorded, Json::Array(answers));
}
