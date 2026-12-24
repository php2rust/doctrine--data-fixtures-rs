//! `MongoDBPurger`: purges databases of data before reloading data fixtures.
//!
//! The ODM port's calls are synchronous, so the purge is done when its
//! future is first polled.
//!
//! Upstream: doctrine/data-fixtures src/Purger/MongoDBPurger.php src/Purger/MongoDBPurgeMode.php
//! Upstream: doctrine/data-fixtures src/Purger/MongoDBPurgerInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "the document manager is a PHP object, shared with the executor"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::mapping::AbstractClassMetadataFactory;
use php2rust_doctrine_mongodb_odm::DocumentManager;

use super::PurgerInterface;

/// `Doctrine\Common\DataFixtures\Purger\MongoDBPurgeMode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MongoDbPurgeMode {
    /// Purge the collections using `deleteMany()`. Don't create them.
    Delete,
    /// Drop the collections when purging, then recreate them.
    #[default]
    Drop,
}

impl MongoDbPurgeMode {
    /// The backed enum's `$value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Delete => "delete",
            Self::Drop => "drop",
        }
    }

    /// `MongoDBPurgeMode::tryFrom($value)`.
    #[must_use]
    pub fn try_from_value(value: &str) -> Option<Self> {
        [Self::Delete, Self::Drop]
            .into_iter()
            .find(|mode| mode.value() == value)
    }
}

/// `Doctrine\Common\DataFixtures\Purger\MongoDBPurgerInterface`.
pub trait MongoDbPurgerInterface: PurgerInterface {
    /// Sets the `DocumentManager` instance this purger instance should use.
    fn set_document_manager(&self, dm: Arc<DocumentManager>);
}

struct State {
    dm: Option<Arc<DocumentManager>>,
    purge_mode: MongoDbPurgeMode,
}

/// `Doctrine\Common\DataFixtures\Purger\MongoDBPurger`.
pub struct MongoDbPurger(Mutex<State>);

impl MongoDbPurger {
    /// `new MongoDBPurger($dm)`: the document manager used for persistence.
    #[must_use]
    pub const fn new(dm: Option<Arc<DocumentManager>>) -> Self {
        Self(Mutex::new(State {
            dm,
            purge_mode: MongoDbPurgeMode::Drop,
        }))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards single assignments: PHP has no locks to poison"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets if the purge should be done through collection `drop()` or
    /// `deleteMany()`.
    pub fn set_purge_mode(&self, mode: MongoDbPurgeMode) {
        self.state().purge_mode = mode;
    }

    /// Gets the purge mode.
    #[must_use]
    pub fn get_purge_mode(&self) -> MongoDbPurgeMode {
        self.state().purge_mode
    }

    /// Retrieves the `DocumentManager` instance this purger instance is
    /// using.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the purger has none.
    pub fn get_object_manager(&self) -> Result<Arc<DocumentManager>, Thrown> {
        self.state().dm.clone().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Doctrine\\Common\\DataFixtures\\Purger\\MongoDBPurger::getObjectManager(): Return value must be of type Doctrine\\ODM\\MongoDB\\DocumentManager, null returned",
                0,
            )
        })
    }

    fn run(&self) -> Result<(), Thrown> {
        let (dm, purge_mode) = {
            let state = self.state();
            (state.dm.clone(), state.purge_mode)
        };
        let dm = dm.ok_or_else(|| {
            Thrown::new(
                "Error",
                "Call to a member function getMetadataFactory() on null",
                0,
            )
        })?;
        match purge_mode {
            MongoDbPurgeMode::Delete => purge_with_delete(&dm),
            MongoDbPurgeMode::Drop => purge_with_drop(&dm),
        }
    }
}

fn purge_with_delete(dm: &DocumentManager) -> Result<(), Thrown> {
    for metadata in dm.get_metadata_factory().get_all_metadata()? {
        if metadata.read().is_mapped_superclass {
            continue;
        }

        dm.get_document_collection(metadata.name())?
            .delete_many(&Value::Array(PhpArray::new()), &PhpArray::new())?;
    }
    Ok(())
}

fn purge_with_drop(dm: &DocumentManager) -> Result<(), Thrown> {
    for metadata in dm.get_metadata_factory().get_all_metadata()? {
        if metadata.read().is_mapped_superclass {
            continue;
        }

        dm.get_document_collection(metadata.name())?
            .drop(&PhpArray::new())?;
    }

    let schema_manager = dm.get_schema_manager();
    schema_manager.create_collections(None, None)?;
    schema_manager.ensure_indexes(None, None, false)?;
    schema_manager.create_search_indexes()
}

impl PurgerInterface for MongoDbPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move { self.run() })
    }
}

impl MongoDbPurgerInterface for MongoDbPurger {
    fn set_document_manager(&self, dm: Arc<DocumentManager>) {
        self.state().dm = Some(dm);
    }
}
