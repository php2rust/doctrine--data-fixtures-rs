//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/DryRunORMExecutorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::FixtureInterface;
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor, DryRunOrmExecutor};
use php2rs_doctrine_orm::decorator::Decorated;

use crate::common::mocks::{MockEntityManager, MockFixture, MockPurger};
use crate::common::{Em, assert_thrown, sqlite_entity_manager};

struct Mocks {
    em: Arc<Decorated<MockEntityManager>>,
    purger: Arc<MockPurger>,
    fixture: Arc<MockFixture>,
}

impl Mocks {
    async fn new(throws: Option<Thrown>) -> Self {
        let em = MockEntityManager::new(sqlite_entity_manager().await);
        Self {
            em: Arc::new(Decorated(em)),
            purger: Arc::default(),
            fixture: Arc::new(MockFixture {
                throws,
                ..MockFixture::default()
            }),
        }
    }

    async fn execute(&self, append: bool) -> Result<(), Thrown> {
        let executor = DryRunOrmExecutor::new(
            Arc::clone(&self.em) as _,
            Some(Arc::clone(&self.purger) as _),
        );
        let fixture: Arc<dyn FixtureInterface> = self.fixture.clone();
        executor.execute(&[fixture], append).await
    }

    /// The `expects()` of the entity manager, the purger and the fixture.
    fn assert_calls(&self, flush: usize, purge: usize) {
        assert_eq!(self.em.begin_transaction.count(), 1);
        assert_eq!(self.em.flush.count(), flush);
        assert_eq!(self.em.rollback.count(), 1);
        assert_eq!(self.em.close.count(), 1);
        assert_eq!(self.purger.purge.count(), purge);
        let em: Em = self.em.clone();
        self.fixture.assert_loaded_once_with(&em);
    }
}

#[tokio::test]
async fn testExecuteWithNoPurge() {
    let mocks = Mocks::new(None).await;
    mocks.execute(true).await.unwrap();
    mocks.assert_calls(1, 0);
}

#[tokio::test]
async fn testExecuteWithPurge() {
    let mocks = Mocks::new(None).await;
    mocks.execute(false).await.unwrap();
    mocks.assert_calls(1, 1);
}

#[tokio::test]
async fn testExecuteRollbackOnException() {
    let mocks = Mocks::new(Some(Thrown::new("RuntimeException", "", 0))).await;
    assert_thrown(mocks.execute(true).await, "RuntimeException", "");
    mocks.assert_calls(0, 0);
}
