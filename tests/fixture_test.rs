//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/FixtureTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::FixtureInterface;
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;

use crate::common::mocks::StubObjectManager;

/// `Doctrine\Tests\Common\DataFixtures\MyFixture2`.
#[derive(Default)]
struct MyFixture2 {
    loaded: AtomicBool,
}

impl FixtureInterface for MyFixture2 {
    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        self.loaded.store(true, Ordering::SeqCst);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn testFixtureInterface() {
    let em: Arc<dyn ObjectManager> = Arc::new(StubObjectManager::default());
    let fixture = MyFixture2::default();
    fixture.load(&em).await.unwrap();

    assert!(fixture.loaded.load(Ordering::SeqCst));
}
