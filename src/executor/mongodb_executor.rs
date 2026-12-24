//! `MongoDBExecutor`: executes data fixtures with a document manager.
//!
//! Upstream: doctrine/data-fixtures src/Executor/MongoDBExecutor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_event_manager::{EventListener, EventSubscriber};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rust_doctrine_mongodb_odm::DocumentManager;

use super::{AbstractExecutor, ExecutorState};
use crate::event::listener::MongoDbReferenceListener;
use crate::fixture::FixtureInterface;
use crate::purger::MongoDbPurgerInterface;
use crate::reference_repository::AbstractReferenceRepository;

/// `Doctrine\Common\DataFixtures\Executor\MongoDBExecutor`.
pub struct MongoDbExecutor {
    state: ExecutorState,
    dm: Arc<DocumentManager>,
    listener: Arc<MongoDbReferenceListener>,
}

impl MongoDbExecutor {
    /// `new MongoDBExecutor($dm, $purger)`: the document manager used for
    /// persistence, and the purger to use.
    #[must_use]
    pub fn new(dm: Arc<DocumentManager>, purger: Option<Arc<dyn MongoDbPurgerInterface>>) -> Self {
        if let Some(purger) = &purger {
            purger.set_document_manager(Arc::clone(&dm));
        }

        let manager: Arc<dyn ObjectManager> = dm.clone();
        let mut state = ExecutorState::new(manager);
        state.purger = purger.map(|purger| purger as _);

        let listener = Arc::new(MongoDbReferenceListener::new(Arc::clone(
            &state.reference_repository,
        )));
        let subscriber: Arc<dyn EventSubscriber> = listener.clone();
        dm.get_event_manager().add_event_subscriber(subscriber);
        Self {
            state,
            dm,
            listener,
        }
    }

    /// Retrieves the `DocumentManager` instance this executor instance is
    /// using.
    #[must_use]
    pub const fn get_object_manager(&self) -> &Arc<DocumentManager> {
        &self.dm
    }
}

impl AbstractExecutor for MongoDbExecutor {
    fn state(&self) -> &ExecutorState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ExecutorState {
        &mut self.state
    }

    fn set_reference_repository(
        &mut self,
        reference_repository: Arc<dyn AbstractReferenceRepository>,
    ) {
        let events = self.listener.get_subscribed_events();
        let events: Vec<&str> = events.iter().map(String::as_str).collect();
        let listener: Arc<dyn EventListener> = self.listener.clone();
        let event_manager = self.dm.get_event_manager();
        event_manager.remove_event_listener(&events, &listener);

        self.state
            .set_reference_repository(Arc::clone(&reference_repository));

        self.listener = Arc::new(MongoDbReferenceListener::new(reference_repository));
        let subscriber: Arc<dyn EventSubscriber> = self.listener.clone();
        event_manager.add_event_subscriber(subscriber);
    }

    fn execute<'a>(
        &'a self,
        fixtures: &'a [Arc<dyn FixtureInterface>],
        append: bool,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            if !append {
                self.purge().await?;
            }

            let manager: Arc<dyn ObjectManager> = self.dm.clone();
            for fixture in fixtures {
                self.load(&manager, &**fixture).await?;
            }
            Ok(())
        })
    }
}
