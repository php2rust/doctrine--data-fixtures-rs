//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Purger/ORMPurgerExcludeTest.php

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::purger::{OrmPurger, PurgerInterface};
use php2rust_doctrine_dbal::SchemaAssetsFilter;
use php2rust_doctrine_orm::tools::SchemaTool;

use crate::common::entities::{EXCLUDED, INCLUDED};
use crate::common::{Em, create_schema, new_object, set, sqlite_entity_manager_for};

/// Loads test data.
async fn load_test_data() -> Em {
    let em = sqlite_entity_manager_for(&[EXCLUDED, INCLUDED]).await;
    SchemaTool::new(&em).drop_database().await.unwrap();
    create_schema(&em, &[INCLUDED, EXCLUDED]).await;

    for class in [EXCLUDED, INCLUDED] {
        let entity = new_object(class);
        set(&entity, "id", 1);
        em.persist(&entity).unwrap();
    }
    em.flush().await.unwrap();

    em
}

/// `count($repository->findAll())`.
async fn count(em: &Em, class: &str) -> usize {
    let repository = em.get_repository(class).unwrap();
    repository.find_all().await.unwrap().len()
}

/// Executes the test purge.
async fn execute_test_purge(list: Vec<String>, filter: Option<SchemaAssetsFilter>) {
    let em = load_test_data().await;

    assert!(count(&em, INCLUDED).await > 0);
    assert!(count(&em, EXCLUDED).await > 0);

    if let Some(filter) = filter {
        em.get_connection()
            .get_configuration()
            .set_schema_assets_filter(filter);
    }

    let purger = OrmPurger::new(Some(Arc::clone(&em)), list);
    purger.purge().await.unwrap();

    assert_eq!(count(&em, INCLUDED).await, 0);
    assert!(count(&em, EXCLUDED).await > 0);
}

/// Test for purge exclusion using an explicit exclusion list.
#[tokio::test]
async fn testPurgeExcludeUsingList() {
    execute_test_purge(vec!["ExcludedEntity".to_owned()], None).await;
}

#[tokio::test]
async fn testPurgeExcludeUsingFilterCallable() {
    execute_test_purge(
        Vec::new(),
        Some(Arc::new(|table| !table.starts_with("ExcludedEntity"))),
    )
    .await;
}
