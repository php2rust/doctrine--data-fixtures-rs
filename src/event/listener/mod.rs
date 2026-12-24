//! `Doctrine\Common\DataFixtures\Event\Listener`.
//!
//! Upstream: none

#[cfg(feature = "mongodb-odm")]
mod mongodb_reference_listener;
mod orm_reference_listener;

#[cfg(feature = "mongodb-odm")]
pub use mongodb_reference_listener::MongoDbReferenceListener;
pub use orm_reference_listener::OrmReferenceListener;
