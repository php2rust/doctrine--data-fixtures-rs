//! `Doctrine\Common\DataFixtures\Executor`.
//!
//! Upstream: doctrine/data-fixtures src/Executor/AbstractExecutor.php

#![expect(
    clippy::disallowed_types,
    reason = "the purger, the repository, the logger and the fixtures are PHP objects, shared with the caller"
)]

#[cfg(feature = "mongodb-odm")]
mod mongodb_executor;
mod orm_executors;
#[cfg(feature = "phpcr-odm")]
mod phpcr_executor;

use std::sync::Arc;

#[cfg(feature = "mongodb-odm")]
pub use mongodb_executor::MongoDbExecutor;
pub use orm_executors::{DryRunOrmExecutor, MultipleTransactionOrmExecutor, OrmExecutor};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
#[cfg(feature = "phpcr-odm")]
pub use phpcr_executor::{PhpcrExecutor, TransactionalFunc, TransactionalInterface};
use psr_log::{Context, LoggerInterface};

use crate::fixture::FixtureInterface;
use crate::purger::PurgerInterface;
use crate::reference_repository::{AbstractReferenceRepository, ReferenceRepository};

/// The properties of `AbstractExecutor`.
pub struct ExecutorState {
    logger: Option<Arc<dyn LoggerInterface>>,
    /// Purger instance for purging the database before loading data
    /// fixtures.
    purger: Option<Arc<dyn PurgerInterface>>,
    /// Fixture reference repository.
    reference_repository: Arc<dyn AbstractReferenceRepository>,
}

impl ExecutorState {
    /// `AbstractExecutor::__construct($manager)`.
    #[must_use]
    pub fn new(manager: Arc<dyn ObjectManager>) -> Self {
        Self {
            logger: None,
            purger: None,
            reference_repository: Arc::new(ReferenceRepository::new(manager)),
        }
    }

    /// `$this->logger`.
    #[must_use]
    pub const fn logger(&self) -> Option<&Arc<dyn LoggerInterface>> {
        self.logger.as_ref()
    }

    /// `$this->referenceRepository = $referenceRepository`.
    pub fn set_reference_repository(
        &mut self,
        reference_repository: Arc<dyn AbstractReferenceRepository>,
    ) {
        self.reference_repository = reference_repository;
    }
}

/// `Doctrine\Common\DataFixtures\Executor\AbstractExecutor`.
pub trait AbstractExecutor: Send + Sync {
    /// The executor's properties.
    fn state(&self) -> &ExecutorState;

    /// The executor's properties, to change them.
    fn state_mut(&mut self) -> &mut ExecutorState;

    /// Gets the fixture reference repository.
    fn get_reference_repository(&self) -> &Arc<dyn AbstractReferenceRepository> {
        &self.state().reference_repository
    }

    /// Sets the fixture reference repository.
    fn set_reference_repository(
        &mut self,
        reference_repository: Arc<dyn AbstractReferenceRepository>,
    ) {
        self.state_mut()
            .set_reference_repository(reference_repository);
    }

    /// `LoggerAwareInterface::setLogger($logger)`.
    fn set_logger(&mut self, logger: Arc<dyn LoggerInterface>) {
        self.state_mut().logger = Some(logger);
    }

    /// Sets the purger instance to use for this executor instance.
    fn set_purger(&mut self, purger: Arc<dyn PurgerInterface>) {
        self.state_mut().purger = Some(purger);
    }

    /// Gets the purger instance.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the executor has none.
    fn get_purger(&self) -> Result<&Arc<dyn PurgerInterface>, Thrown> {
        self.state().purger.as_ref().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Doctrine\\Common\\DataFixtures\\Executor\\AbstractExecutor::getPurger(): Return value must be of type Doctrine\\Common\\DataFixtures\\Purger\\PurgerInterface, null returned",
                0,
            )
        })
    }

    /// Loads a fixture with the given persistence manager.
    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
        fixture: &'a dyn FixtureInterface,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            if let Some(logger) = &self.state().logger {
                let prefix = fixture
                    .as_ordered()
                    .map_or_default(|ordered| format!("[{}] ", ordered.get_order()));
                logger.debug(
                    &format!("loading {prefix}{}", fixture.class()),
                    Context::new(),
                );
            }

            // additionally pass the instance of reference repository to shared fixtures
            if let Some(shared) = fixture.as_shared() {
                shared.set_reference_repository(Arc::clone(&self.state().reference_repository));
            }

            fixture.load(manager).await?;
            manager.clear()
        })
    }

    /// Purges the database before loading.
    ///
    /// The future gives an `Exception` if the purger is not defined.
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move {
            let Some(purger) = &self.state().purger else {
                return Err(Thrown::new(
                    "Exception",
                    "Doctrine\\Common\\DataFixtures\\Purger\\PurgerInterface instance is required if you want to purge the database before loading your data fixtures.",
                    0,
                ));
            };

            if let Some(logger) = &self.state().logger {
                logger.debug("purging database", Context::new());
            }

            purger.purge().await
        })
    }

    /// Executes the given data fixtures; `append` is whether to append them
    /// or to purge the database before loading.
    fn execute<'a>(
        &'a self,
        fixtures: &'a [Arc<dyn FixtureInterface>],
        append: bool,
    ) -> BoxFuture<'a, Result<(), Thrown>>;
}
