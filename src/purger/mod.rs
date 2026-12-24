//! `Doctrine\Common\DataFixtures\Purger`.
//!
//! Upstream: doctrine/data-fixtures src/Purger/PurgerInterface.php src/Purger/ORMPurgerInterface.php

#[cfg(feature = "mongodb-odm")]
mod mongodb_purger;
mod orm_purger;
#[cfg(feature = "phpcr-odm")]
mod phpcr_purger;

#[expect(
    clippy::disallowed_types,
    reason = "the entity manager is a PHP object, shared by the executor and the purger"
)]
use std::sync::Arc;

#[cfg(feature = "mongodb-odm")]
pub use mongodb_purger::{MongoDbPurgeMode, MongoDbPurger, MongoDbPurgerInterface};
pub use orm_purger::{OrmPurger, PurgeMode};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_orm::entity_manager_interface::{BoxFuture, EntityManagerInterface};
#[cfg(feature = "phpcr-odm")]
pub use phpcr_purger::{PhpcrPurger, PhpcrPurgerInterface};

/// `Doctrine\Common\DataFixtures\Purger\PurgerInterface`.
pub trait PurgerInterface: Send + Sync {
    /// Purges the data from the database for the given `EntityManager`.
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>>;
}

/// `Doctrine\Common\DataFixtures\Purger\ORMPurgerInterface`.
pub trait OrmPurgerInterface: PurgerInterface {
    /// Sets the `EntityManagerInterface` instance this purger instance
    /// should use.
    #[expect(
        clippy::disallowed_types,
        reason = "the entity manager is a PHP object, shared by the executor and the purger"
    )]
    fn set_entity_manager(&self, em: Arc<dyn EntityManagerInterface>);
}
