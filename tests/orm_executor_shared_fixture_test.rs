//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/ORMExecutorSharedFixtureTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_doctrine_data_fixtures::FixtureInterface;
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor, OrmExecutor};
use php2rs_doctrine_data_fixtures::purger::OrmPurger;

use crate::common::entities::{ROLE, USER};
use crate::common::fixtures::{RoleFixture, UserFixture};
use crate::common::mocks::MockFixture;
use crate::common::{create_schema, get, same, sqlite_entity_manager};

#[tokio::test]
async fn testFixtureExecution() {
    let em = sqlite_entity_manager().await;
    let purger = Arc::new(OrmPurger::new(None, Vec::new()));
    let executor = OrmExecutor::new(Arc::clone(&em), Some(purger));

    let reference_repository = executor.get_reference_repository();
    let fixture = Arc::new(MockFixture {
        is_shared: true,
        ..MockFixture::default()
    });
    let fixtures: [Arc<dyn FixtureInterface>; 1] = [fixture.clone()];

    executor.execute(&fixtures, true).await.unwrap();

    fixture.assert_loaded_once_with(&em);
    let repositories = fixture.repositories.lock().unwrap().clone();
    assert_eq!(repositories.len(), 1);
    assert!(same(&repositories[0], reference_repository));
}

#[tokio::test]
async fn testSharedFixtures() {
    let em = sqlite_entity_manager().await;
    create_schema(&em, &[ROLE, USER]).await;

    let purger = Arc::new(OrmPurger::new(None, Vec::new()));
    let executor = OrmExecutor::new(em, Some(purger));

    let fixtures: [Arc<dyn FixtureInterface>; 2] = [
        Arc::new(RoleFixture::default()),
        Arc::new(UserFixture::default()),
    ];
    executor.execute(&fixtures, true).await.unwrap();

    let reference_repository = executor.get_reference_repository();
    assert_eq!(reference_repository.get_references_by_class().len(), 2);

    let role = reference_repository
        .get_reference("admin-role", ROLE)
        .await
        .unwrap();
    assert_eq!(role.class(), ROLE);
    assert_eq!(get(&role, "name"), Value::from("admin"));

    let user = reference_repository
        .get_reference("admin", USER)
        .await
        .unwrap();
    assert_eq!(user.class(), USER);
    assert_eq!(get(&user, "email"), Value::from("admin@example.com"));
}
