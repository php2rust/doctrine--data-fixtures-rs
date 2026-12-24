//! `PHPCRExecutor`: executes data fixtures with a document manager for
//! PHPCR.
//!
//! Upstream: doctrine/data-fixtures src/Executor/PHPCRExecutor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_phpcr_odm::DocumentManagerInterface;

use super::{AbstractExecutor, ExecutorState};
use crate::fixture::FixtureInterface;
use crate::purger::PhpcrPurgerInterface;

/// The function that `transactional()` gets.
pub type TransactionalFunc<'a> =
    Box<dyn FnOnce(Arc<dyn ObjectManager>) -> BoxFuture<'a, Result<(), Thrown>> + Send + 'a>;

/// A document manager with a method `transactional()`.
///
/// `PHPCRExecutor` asks for the method with `method_exists()`. The document
/// manager of the ODM does not have it.
pub trait TransactionalInterface: Send + Sync {
    /// Calls `func` with the document manager, in a transaction.
    fn transactional<'a>(
        &'a self,
        func: TransactionalFunc<'a>,
    ) -> BoxFuture<'a, Result<(), Thrown>>;
}

/// `Doctrine\Common\DataFixtures\Executor\PHPCRExecutor`.
pub struct PhpcrExecutor {
    state: ExecutorState,
    dm: Arc<dyn DocumentManagerInterface>,
    transactional: Option<Arc<dyn TransactionalInterface>>,
}

impl PhpcrExecutor {
    /// `new PHPCRExecutor($dm, $purger)`: the document manager used for
    /// persisting the fixtures, and the purger that removes the current
    /// data.
    #[must_use]
    pub fn new(
        dm: Arc<dyn DocumentManagerInterface>,
        purger: Option<Arc<dyn PhpcrPurgerInterface>>,
    ) -> Self {
        let manager: Arc<dyn ObjectManager> = dm.clone();
        let mut state = ExecutorState::new(manager);
        if let Some(purger) = purger {
            purger.set_document_manager(Arc::clone(&dm));
            state.purger = Some(purger);
        }
        Self {
            state,
            dm,
            transactional: None,
        }
    }

    /// The executor for a document manager that has `transactional()`:
    /// `transactional` is that manager.
    #[must_use]
    pub fn with_transactional(mut self, transactional: Arc<dyn TransactionalInterface>) -> Self {
        self.transactional = Some(transactional);
        self
    }

    /// `getObjectManager()`.
    #[must_use]
    pub const fn get_object_manager(&self) -> &Arc<dyn DocumentManagerInterface> {
        &self.dm
    }

    async fn run(
        &self,
        manager: Arc<dyn ObjectManager>,
        fixtures: &[Arc<dyn FixtureInterface>],
        append: bool,
    ) -> Result<(), Thrown> {
        if !append {
            self.purge().await?;
        }
        for fixture in fixtures {
            self.load(&manager, &**fixture).await?;
        }
        Ok(())
    }
}

impl AbstractExecutor for PhpcrExecutor {
    fn state(&self) -> &ExecutorState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ExecutorState {
        &mut self.state
    }

    fn execute<'a>(
        &'a self,
        fixtures: &'a [Arc<dyn FixtureInterface>],
        append: bool,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        let function = move |manager| -> BoxFuture<'a, Result<(), Thrown>> {
            Box::pin(self.run(manager, fixtures, append))
        };
        self.transactional.as_ref().map_or_else(
            || function(self.dm.clone()),
            |dm| dm.transactional(Box::new(function)),
        )
    }
}
