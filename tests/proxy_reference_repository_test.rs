//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/ProxyReferenceRepositoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_doctrine_data_fixtures::{AbstractReferenceRepository, ProxyReferenceRepository};
use php2rs_doctrine_orm::entity_manager_interface::object_manager_of;

use crate::common::entities::{LINK, ROLE};
use crate::common::uuid::{UUID, classes, uuid};
use crate::common::{Em, create_schema, get, is_proxy, new_object, set, sqlite_entity_manager};
use crate::reference_repository_test::{
    add_listener, assert_reference_entry, assert_reference_identity_population,
    assert_reference_multiple_entries, load_role_fixture,
};

fn repository(em: &Em) -> Arc<ProxyReferenceRepository> {
    let repository = ProxyReferenceRepository::new(object_manager_of(Arc::clone(em)));
    Arc::new(repository.with_identity_classes(classes()))
}

/// A new repository from the serialized data of `repository`.
async fn reconstruct(
    em: &Em,
    repository: &ProxyReferenceRepository,
) -> Arc<ProxyReferenceRepository> {
    let serialized_data = repository.serialize().unwrap();
    let proxy_reference_repository = self::repository(em);
    proxy_reference_repository
        .unserialize(serialized_data.as_bytes())
        .await
        .unwrap();
    proxy_reference_repository
}

#[tokio::test]
async fn testReferenceEntry() {
    let em = sqlite_entity_manager().await;
    assert_reference_entry(&*repository(&em));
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

    // test reference reconstruction from serialized data (was managed)
    let reconstructed = reconstruct(&em, &repository).await;
    let reference = reconstructed
        .get_reference("admin-role", ROLE)
        .await
        .unwrap();

    // before clearing, the reference is not yet a proxy
    assert!(!is_proxy(&reference));
    assert_eq!(reference.class(), ROLE);

    // now test reference reconstruction from identity
    em.clear().unwrap();
    let reference = repository.get_reference("admin-role", ROLE).await.unwrap();
    assert!(is_proxy(&reference));

    // test reference reconstruction from serialized data (was identity)
    let reconstructed = reconstruct(&em, &repository).await;
    let reference = reconstructed
        .get_reference("admin-role", ROLE)
        .await
        .unwrap();
    assert!(is_proxy(&reference));
}

#[tokio::test]
async fn testReconstructionOfCustomTypedId() {
    let em = sqlite_entity_manager().await;
    let repository = repository(&em);
    add_listener(&em, &repository);
    create_schema(&em, &[LINK]).await;

    let link = new_object(LINK);
    set(
        &link,
        "id",
        Value::Object(uuid("5e48c0d7-78c2-44f5-bed0-e7970b2822b8")),
    );
    set(&link, "url", "http://example.com");

    repository.add_reference("home-link", &link).unwrap();
    em.persist(&link).unwrap();
    em.flush().await.unwrap();
    em.clear().unwrap();

    let reconstructed = reconstruct(&em, &repository).await;
    let link = reconstructed
        .get_reference("home-link", LINK)
        .await
        .unwrap();

    assert_eq!(get(&link, "id").as_object().unwrap().class(), UUID);
}

#[tokio::test]
async fn testReferenceMultipleEntries() {
    let em = sqlite_entity_manager().await;
    assert_reference_multiple_entries(&em, &repository(&em)).await;
}
