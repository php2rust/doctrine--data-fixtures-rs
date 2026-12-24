//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Executor/AbstractExecutorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::FixtureInterface;
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor, ExecutorState};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use psr_log::{Context, LogLevel, LoggerInterface};

use crate::common::fixtures::EmptyFixture;
use crate::common::mocks::{MockPurger, StubObjectManager};

/// `Psr\Log\Test\TestLogger`.
#[derive(Default)]
struct TestLogger(Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

impl TestLogger {
    fn has_debug_that_contains(&self, text: &str) -> bool {
        self.0
            .lock()
            .unwrap()
            .iter()
            .any(|(level, message)| *level == LogLevel::Debug && message.contains(text))
    }
}

/// The anonymous class of `bootstrapExecutor()`.
struct Executor(ExecutorState);

impl AbstractExecutor for Executor {
    fn state(&self) -> &ExecutorState {
        &self.0
    }

    fn state_mut(&mut self) -> &mut ExecutorState {
        &mut self.0
    }

    fn execute<'a>(
        &'a self,
        _fixtures: &'a [Arc<dyn FixtureInterface>],
        _append: bool,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        self.0.logger().unwrap().debug("Executed!", Context::new());
        Box::pin(async { Ok(()) })
    }
}

fn stub_manager() -> Arc<dyn ObjectManager> {
    Arc::new(StubObjectManager::default())
}

fn bootstrap_executor(logger: &Arc<TestLogger>) -> Executor {
    let mut executor = Executor(ExecutorState::new(stub_manager()));
    executor.set_logger(Arc::clone(logger) as _);
    executor
}

#[tokio::test]
async fn testLogOnLoad() {
    let logger = Arc::new(TestLogger::default());
    let executor = bootstrap_executor(&logger);

    let dummy =
        EmptyFixture::plain("Doctrine\\Tests\\Common\\DataFixtures\\Executor\\DummyFixture");
    executor.load(&stub_manager(), &*dummy).await.unwrap();
    assert!(logger.has_debug_that_contains(
        "loading Doctrine\\Tests\\Common\\DataFixtures\\Executor\\DummyFixture"
    ));

    let ordered = EmptyFixture::ordered(
        "Doctrine\\Tests\\Common\\DataFixtures\\Executor\\DummyOrderedFixture",
        42,
    );
    executor.load(&stub_manager(), &*ordered).await.unwrap();
    assert!(logger.has_debug_that_contains(
        "loading [42] Doctrine\\Tests\\Common\\DataFixtures\\Executor\\DummyOrderedFixture"
    ));
}

#[tokio::test]
async fn testLogOnPurge() {
    let logger = Arc::new(TestLogger::default());
    let mut executor = bootstrap_executor(&logger);
    executor.set_purger(Arc::new(MockPurger::default()));
    executor.purge().await.unwrap();
    assert!(logger.has_debug_that_contains("purging database"));
}
