//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/ORMExecutorTest.php

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::FixtureInterface;
use php2rust_doctrine_data_fixtures::executor::{
    AbstractExecutor, MultipleTransactionOrmExecutor, OrmExecutor,
};
use php2rust_doctrine_orm::decorator::Decorated;

use crate::common::mocks::{MockEntityManager, MockFixture, MockPurger};
use crate::common::sqlite_entity_manager;

/// `$executor->execute([$fixture], $append)`: the fixture is loaded once,
/// with the entity manager.
macro_rules! assert_executes {
    ($executor:ident, $em:expr, $purger:expr, $append:expr) => {{
        let executor = $executor::new(Arc::clone(&$em), $purger);
        let fixture = Arc::new(MockFixture::default());
        let fixtures: [Arc<dyn FixtureInterface>; 1] = [fixture.clone()];
        executor.execute(&fixtures, $append).await.unwrap();
        fixture.assert_loaded_once_with(&$em);
    }};
}

/// `$executor->execute($fixtures)` with a mocked entity manager: how often
/// `wrapInTransaction()` was called.
macro_rules! count_transactional_calls {
    ($executor:ident, $fixtures:expr) => {{
        let em = MockEntityManager::new(sqlite_entity_manager().await);
        let em = Arc::new(Decorated(em));
        let executor = $executor::new(em.clone(), None);
        executor.execute($fixtures, false).await.unwrap();
        em.wrap_in_transaction.count()
    }};
}

fn two_fixtures() -> [Arc<dyn FixtureInterface>; 2] {
    let fixture = Arc::new(MockFixture::default());
    [fixture.clone(), fixture]
}

#[tokio::test]
async fn testExecuteWithNoPurge() {
    let em = sqlite_entity_manager().await;
    let purger = Arc::new(MockPurger::default());
    assert_executes!(OrmExecutor, em, Some(purger.clone()), true);
    purger.assert_set_once_with(&em);
}

#[tokio::test]
async fn testExecuteSingleTransactionsCountTransactionalCalls() {
    // We call wrapInTransaction once for purge and for the fixtures (load)
    assert_eq!(count_transactional_calls!(OrmExecutor, &two_fixtures()), 1);
}

#[tokio::test]
async fn testExecuteWithPurge() {
    let em = sqlite_entity_manager().await;
    let purger = Arc::new(MockPurger::default());
    assert_executes!(OrmExecutor, em, Some(purger.clone()), false);
    assert_eq!(purger.purge.count(), 1);
}

#[tokio::test]
async fn testExecuteTransaction() {
    let em = sqlite_entity_manager().await;
    assert_executes!(OrmExecutor, em, None, true);
}

#[tokio::test]
async fn testCustomLegacyEntityManager() {
    assert_eq!(count_transactional_calls!(OrmExecutor, &[]), 1);
}

#[tokio::test]
async fn testExecuteMultipleTransactionsWithNoPurge() {
    let em = sqlite_entity_manager().await;
    let purger = Arc::new(MockPurger::default());
    assert_executes!(
        MultipleTransactionOrmExecutor,
        em,
        Some(purger.clone()),
        true
    );
    purger.assert_set_once_with(&em);
}

#[tokio::test]
async fn testExecuteMultipleTransactionsWithPurge() {
    let em = sqlite_entity_manager().await;
    let purger = Arc::new(MockPurger::default());
    assert_executes!(
        MultipleTransactionOrmExecutor,
        em,
        Some(purger.clone()),
        false
    );
    assert_eq!(purger.purge.count(), 1);
}

#[tokio::test]
async fn testExecuteMultipleTransactionsCountTransactionalCalls() {
    // We call wrapInTransaction once for purge and twice for the fixtures (load)
    assert_eq!(
        count_transactional_calls!(MultipleTransactionOrmExecutor, &two_fixtures()),
        3
    );
}
