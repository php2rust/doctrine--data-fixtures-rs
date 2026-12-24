//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/ReferenceRepositoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::event::listener::OrmReferenceListener;
use php2rs_doctrine_data_fixtures::{
    AbstractReferenceRepository, FixtureInterface, ReferenceRepository,
};
use php2rs_doctrine_orm::entity_manager_interface::{entity_manager_of, object_manager_of};
use php2rs_doctrine_persistence::ObjectManager;

use crate::common::entities::{ROLE, new_user, role, role_named};
use crate::common::fixtures::RoleFixture;
use crate::common::mocks::{Calls, MockClassMetadata, MockReferenceRepository, StubObjectManager};
use crate::common::{
    Em, assert_thrown, create_schema, get, identity, is_proxy, names, same, set,
    sqlite_entity_manager,
};

fn repository(em: &Em) -> Arc<ReferenceRepository> {
    Arc::new(ReferenceRepository::new(object_manager_of(Arc::clone(em))))
}

/// `$em->getEventManager()->addEventSubscriber(new ORMReferenceListener($repository))`.
pub fn add_listener<R: AbstractReferenceRepository + 'static>(em: &Em, repository: &Arc<R>) {
    let listener = OrmReferenceListener::new(Arc::clone(repository) as _);
    em.get_event_manager()
        .add_event_subscriber(Arc::new(listener));
}

/// A `RoleFixture` loaded with the repository.
pub async fn load_role_fixture<R: AbstractReferenceRepository + 'static>(
    em: &Em,
    repository: &Arc<R>,
) {
    let role_fixture = RoleFixture::default();
    role_fixture
        .as_shared()
        .unwrap()
        .set_reference_repository(Arc::clone(repository) as _);
    role_fixture
        .load(&object_manager_of(Arc::clone(em)))
        .await
        .unwrap();
}

/// The body of `testReferenceEntry()`, for both repositories.
pub fn assert_reference_entry(repository: &dyn AbstractReferenceRepository) {
    let role = role_named("admin");
    set(&role, "id", 1);

    repository.add_reference("test", &role).unwrap();

    let references = repository.get_references_by_class();
    assert_eq!(references.len(), 1);
    let roles = names(&references, ROLE);
    assert_eq!(roles.len(), 1);
    let reference = roles.get(&Key::from("test")).unwrap();
    assert_eq!(reference.as_object().unwrap().class(), ROLE);
}

/// The body of `testReferenceIdentityPopulation()`, for both repositories.
pub async fn assert_reference_identity_population() {
    let em = sqlite_entity_manager().await;
    let repository = Arc::new(MockReferenceRepository::new(object_manager_of(Arc::clone(
        &em,
    ))));
    add_listener(&em, &repository);
    create_schema(&em, &[ROLE]).await;

    load_role_fixture(&em, &repository).await;

    assert_eq!(*repository.add_reference.lock().unwrap(), ["admin-role"]);
    assert_eq!(repository.get_reference_names.count(), 1);
    assert_eq!(
        *repository.set_reference_identity.lock().unwrap(),
        [("admin-role".to_owned(), Value::Array(identity(1)))]
    );
}

/// The body of `testReferenceMultipleEntries()`, for both repositories.
pub async fn assert_reference_multiple_entries<R: AbstractReferenceRepository + 'static>(
    em: &Em,
    repository: &Arc<R>,
) {
    add_listener(em, repository);
    create_schema(em, &[ROLE]).await;

    let role = role_named("admin");
    em.persist(&role).unwrap();

    repository.add_reference("admin", &role).unwrap();
    repository.add_reference("duplicate", &role).unwrap();

    em.flush().await.unwrap();
    em.clear().unwrap();

    for name in ["admin", "duplicate"] {
        assert!(is_proxy(
            &repository.get_reference(name, ROLE).await.unwrap()
        ));
    }
}

/// `$role->setName('role_name')`, persisted and flushed.
async fn flushed_role(em: &Em) -> Object {
    create_schema(em, &[ROLE]).await;
    let role = role_named("role_name");
    em.persist(&role).unwrap();
    em.flush().await.unwrap();
    role
}

#[tokio::test]
async fn testReferenceEntry() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);

    let manager = entity_manager_of(Arc::clone(repository.get_manager())).unwrap();
    assert!(same(&em, &manager));

    assert_reference_entry(&*repository);
}

#[tokio::test]
async fn testReferenceIdentityPopulation() {
    assert_reference_identity_population().await;
}

#[tokio::test]
async fn testReferenceReconstruction() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    add_listener(&em, &repository);
    create_schema(&em, &[ROLE]).await;

    load_role_fixture(&em, &repository).await;

    // first test against managed state
    let reference = repository.get_reference("admin-role", ROLE).await.unwrap();
    assert!(!is_proxy(&reference));

    // now test reference reconstruction from identity
    em.clear().unwrap();
    let reference = repository.get_reference("admin-role", ROLE).await.unwrap();
    assert!(is_proxy(&reference));
}

#[tokio::test]
async fn testReferenceMultipleEntries() {
    let em = sqlite_entity_manager().await;
    assert_reference_multiple_entries(&em, &repository(&em)).await;
}

/// `getReference($name, Role::class)` throws.
async fn assert_undefined(name: &str) {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);

    assert_thrown(
        repository.get_reference(name, ROLE).await,
        "OutOfBoundsException",
        &format!("Reference to \"{name}\" for class \"{ROLE}\" does not exist"),
    );
}

#[tokio::test]
async fn testUndefinedReference() {
    assert_undefined("foo").await;
}

#[tokio::test]
async fn testLegacyUndefinedReference() {
    assert_undefined("foo").await;
}

#[tokio::test]
async fn testThrowsExceptionAddingDuplicatedReference() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    repository
        .add_reference("duplicated_reference", &role())
        .unwrap();

    assert_thrown(
        repository.add_reference("duplicated_reference", &role()),
        "BadMethodCallException",
        &format!(
            "Reference to \"duplicated_reference\" for class \"{ROLE}\" already exists, use method setReference() in order to override it"
        ),
    );
}

#[tokio::test]
async fn testThereIsNoDuplicateWithDifferentClasses() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);

    repository
        .add_reference("not_duplicated_reference", &role())
        .unwrap();
    repository
        .add_reference("not_duplicated_reference", &new_user())
        .unwrap();

    assert_eq!(repository.get_references_by_class().len(), 2);
}

#[tokio::test]
async fn testThrowsExceptionTryingToGetWrongReference() {
    assert_undefined("missing_reference").await;
}

#[tokio::test]
async fn testHasIdentityCheck() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    repository.set_reference_identity("entity", Value::Int(1), ROLE);

    assert!(repository.has_identity("entity", ROLE));
    assert!(!repository.has_identity("invalid_entity", ROLE));
    let mut expected = PhpArray::new();
    expected.insert("entity", Value::Int(1));
    assert_eq!(names(&repository.get_identities_by_class(), ROLE), expected);
}

#[tokio::test]
async fn testSetReferenceHavingIdentifier() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    let role = flushed_role(&em).await;

    repository.set_reference("entity", &role).unwrap();
    let identities = names(&repository.get_identities_by_class(), ROLE);

    assert_eq!(identities.len(), 1);
    assert!(identities.contains_key(&Key::from("entity")));
}

/// A repository whose unit of work is the mock of
/// `testGetIdentifierWhenHasNotBeenManagedYetByUnitOfWork()`:
/// `isInIdentityMap()` returns `true`, then `false`.
struct MockedUnitOfWork {
    repository: ReferenceRepository,
    is_in_identity_map: Calls,
}

impl AbstractReferenceRepository for MockedUnitOfWork {
    fn repository(&self) -> &ReferenceRepository {
        &self.repository
    }

    fn has_identifier(&self, _reference: &Object) -> Result<bool, Thrown> {
        Ok(self.is_in_identity_map.add() == 0)
    }
}

#[test]
fn testGetIdentifierWhenHasNotBeenManagedYetByUnitOfWork() {
    let role = role();
    let identities_expected = identity(1);

    let class_metadata = Arc::new(MockClassMetadata {
        name: ROLE,
        identifier_values: identities_expected.clone(),
        ..MockClassMetadata::default()
    });
    let em: Arc<dyn ObjectManager> = Arc::new(StubObjectManager {
        metadata: Some(Arc::clone(&class_metadata)),
    });

    let repository = MockedUnitOfWork {
        repository: ReferenceRepository::new(em),
        is_in_identity_map: Calls::default(),
    };
    repository.set_reference("entity", &role).unwrap();
    let identities = names(&repository.get_identities_by_class(), ROLE);

    assert_eq!(
        identities.get(&Key::from("entity")),
        Some(&Value::Array(identities_expected))
    );
    assert_eq!(repository.is_in_identity_map.count(), 2);
    assert_eq!(class_metadata.get_identifier_values.count(), 1);
    assert_eq!(class_metadata.get_name.count(), 1);
}

#[tokio::test]
async fn testGivenAReferenceWithNameWithIntegerValueWhenGetReferenceNamesOfEntitiesThenReturnNamesInStringType()
 {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    let role = flushed_role(&em).await;

    // (string) $role->getId()
    let Value::Int(id) = get(&role, "id") else {
        panic!("the id is not an integer");
    };
    repository.set_reference(&id.to_string(), &role).unwrap();

    assert_eq!(repository.get_reference_names(&role).unwrap(), ["1"]);
}
