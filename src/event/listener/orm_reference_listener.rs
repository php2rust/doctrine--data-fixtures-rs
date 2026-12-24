//! `ORMReferenceListener`: populates the identities of stored references.
//!
//! Upstream: doctrine/data-fixtures src/Event/Listener/ORMReferenceListener.php

use std::any::Any;
#[expect(
    clippy::disallowed_types,
    reason = "the listener shares the executor's repository, as PHP objects are shared"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_event_manager::{
    EventArgs, EventListener, EventSubscriber, ListenerError, undefined_method,
};
use php2rs_doctrine_orm::event::LifecycleEventArgs;
use php2rs_doctrine_orm::events;

use crate::reference_repository::AbstractReferenceRepository;

/// `Doctrine\Common\DataFixtures\Event\Listener\ORMReferenceListener`.
#[expect(
    clippy::disallowed_types,
    reason = "the listener shares the executor's repository, as PHP objects are shared"
)]
pub struct OrmReferenceListener {
    reference_repository: Arc<dyn AbstractReferenceRepository>,
}

#[expect(
    clippy::disallowed_types,
    reason = "the listener shares the executor's repository, as PHP objects are shared"
)]
impl OrmReferenceListener {
    /// The PHP class name.
    pub const CLASS: &'static str =
        "Doctrine\\Common\\DataFixtures\\Event\\Listener\\ORMReferenceListener";

    /// `new ORMReferenceListener($referenceRepository)`.
    #[must_use]
    pub const fn new(reference_repository: Arc<dyn AbstractReferenceRepository>) -> Self {
        Self {
            reference_repository,
        }
    }

    /// `postPersist($args)`: populates the identities of stored references.
    ///
    /// # Errors
    ///
    /// What the reference repository or the unit of work throws.
    pub fn post_persist(&self, args: &LifecycleEventArgs) -> Result<(), Thrown> {
        let object = args.get_object();
        for name in self.reference_repository.get_reference_names(object)? {
            let identity = args
                .get_object_manager()
                .get_unit_of_work()
                .get_entity_identifier(object)?;
            self.reference_repository.set_reference_identity(
                &name,
                Value::Array(identity),
                object.class(),
            );
        }
        Ok(())
    }
}

impl EventListener for OrmReferenceListener {
    fn call(&self, event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        if event_name != events::POST_PERSIST {
            return Err(undefined_method(Self::CLASS, event_name));
        }
        let args = (event_args as &dyn Any)
            .downcast_ref::<LifecycleEventArgs>()
            .ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "{}::postPersist(): Argument #1 ($args) must be of type Doctrine\\ORM\\Event\\PostPersistEventArgs",
                        Self::CLASS
                    ),
                    0,
                )
            })?;
        Ok(self.post_persist(args)?)
    }

    fn class(&self) -> &str {
        Self::CLASS
    }
}

impl EventSubscriber for OrmReferenceListener {
    fn get_subscribed_events(&self) -> Vec<String> {
        // would be better to use onClear, but it is supported only in 2.1
        vec![events::POST_PERSIST.to_owned()]
    }
}
