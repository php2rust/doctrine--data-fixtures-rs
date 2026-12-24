//! `PHPCRPurger`: removes all content of a workspace before reloading data
//! fixtures.
//!
//! The calls of PHPCR are synchronous, so the purge is done when its future
//! is first polled.
//!
//! Upstream: doctrine/data-fixtures src/Purger/PHPCRPurger.php src/Purger/PHPCRPurgerInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "the document manager is a PHP object, shared with the executor"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_phpcr_odm::DocumentManagerInterface;
use php2rs_phpcr_phpcr_utils::NodeHelper;

use super::PurgerInterface;

/// `Doctrine\Common\DataFixtures\Purger\PHPCRPurgerInterface`.
pub trait PhpcrPurgerInterface: PurgerInterface {
    /// Sets the `DocumentManager` instance this purger instance should use.
    fn set_document_manager(&self, dm: Arc<dyn DocumentManagerInterface>);
}

/// `Doctrine\Common\DataFixtures\Purger\PHPCRPurger`.
#[derive(Default)]
pub struct PhpcrPurger(Mutex<Option<Arc<dyn DocumentManagerInterface>>>);

impl PhpcrPurger {
    /// `new PHPCRPurger($dm)`.
    #[must_use]
    pub const fn new(dm: Option<Arc<dyn DocumentManagerInterface>>) -> Self {
        Self(Mutex::new(dm))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards single assignments: PHP has no locks to poison"
    )]
    fn dm(&self) -> MutexGuard<'_, Option<Arc<dyn DocumentManagerInterface>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getObjectManager()`.
    #[must_use]
    pub fn get_object_manager(&self) -> Option<Arc<dyn DocumentManagerInterface>> {
        self.dm().clone()
    }

    fn run(&self) -> Result<(), Thrown> {
        let dm = self.get_object_manager().ok_or_else(|| {
            Thrown::new(
                "Error",
                "Call to a member function getPhpcrSession() on null",
                0,
            )
        })?;
        let session = dm.get_phpcr_session();
        NodeHelper::purge_workspace(&*session)?;
        session.save()
    }
}

impl PurgerInterface for PhpcrPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move { self.run() })
    }
}

impl PhpcrPurgerInterface for PhpcrPurger {
    fn set_document_manager(&self, dm: Arc<dyn DocumentManagerInterface>) {
        *self.dm() = Some(dm);
    }
}
