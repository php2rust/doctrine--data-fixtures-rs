//! The executors of the ORM: `ORMExecutor`, `MultipleTransactionORMExecutor`
//! and `DryRunORMExecutor`, with their trait `ORMExecutorCommon`.
//!
//! Upstream wraps an entity manager that is neither an `EntityManager` nor
//! an `EntityManagerDecorator`, because ORM 2's interface has no
//! `wrapInTransaction()`; here every entity manager has it.
//!
//! Upstream: doctrine/data-fixtures src/Executor/ORMExecutorCommon.php src/Executor/ORMExecutor.php
//! Upstream: doctrine/data-fixtures src/Executor/MultipleTransactionORMExecutor.php src/Executor/DryRunORMExecutor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_event_manager::{EventListener, EventSubscriber};
use php2rs_doctrine_orm::entity_manager_interface::{
    BoxFuture, EntityManagerInterface, object_manager_of,
};

use super::{AbstractExecutor, ExecutorState};
use crate::event::listener::OrmReferenceListener;
use crate::fixture::FixtureInterface;
use crate::purger::OrmPurgerInterface;
use crate::reference_repository::AbstractReferenceRepository;

/// `Doctrine\Common\DataFixtures\Executor\ORMExecutorCommon`.
struct OrmExecutorCommon {
    state: ExecutorState,
    em: Arc<dyn EntityManagerInterface>,
    listener: Arc<OrmReferenceListener>,
}

impl OrmExecutorCommon {
    fn new(
        em: Arc<dyn EntityManagerInterface>,
        purger: Option<Arc<dyn OrmPurgerInterface>>,
    ) -> Self {
        if let Some(purger) = &purger {
            purger.set_entity_manager(Arc::clone(&em));
        }

        let mut state = ExecutorState::new(object_manager_of(Arc::clone(&em)));
        state.purger = purger.map(|purger| purger as _);

        let listener = Arc::new(OrmReferenceListener::new(Arc::clone(
            &state.reference_repository,
        )));
        let subscriber: Arc<dyn EventSubscriber> = listener.clone();
        em.get_event_manager().add_event_subscriber(subscriber);
        Self {
            state,
            em,
            listener,
        }
    }

    fn set_reference_repository(
        &mut self,
        reference_repository: Arc<dyn AbstractReferenceRepository>,
    ) {
        let events = self.listener.get_subscribed_events();
        let events: Vec<&str> = events.iter().map(String::as_str).collect();
        let listener: Arc<dyn EventListener> = self.listener.clone();
        let event_manager = self.em.get_event_manager();
        event_manager.remove_event_listener(&events, &listener);

        self.state
            .set_reference_repository(Arc::clone(&reference_repository));

        self.listener = Arc::new(OrmReferenceListener::new(reference_repository));
        let subscriber: Arc<dyn EventSubscriber> = self.listener.clone();
        event_manager.add_event_subscriber(subscriber);
    }
}

/// An executor class that uses `ORMExecutorCommon`; its `run()` is the
/// body of `execute()`.
macro_rules! orm_executor {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub struct $name(OrmExecutorCommon);

        impl $name {
            /// The entity manager to load with, and the purger to use.
            #[must_use]
            pub fn new(
                em: Arc<dyn EntityManagerInterface>,
                purger: Option<Arc<dyn OrmPurgerInterface>>,
            ) -> Self {
                Self(OrmExecutorCommon::new(em, purger))
            }

            /// Retrieves the `EntityManagerInterface` instance this
            /// executor instance is using.
            #[must_use]
            pub const fn get_object_manager(&self) -> &Arc<dyn EntityManagerInterface> {
                &self.0.em
            }
        }

        impl AbstractExecutor for $name {
            fn state(&self) -> &ExecutorState {
                &self.0.state
            }

            fn state_mut(&mut self) -> &mut ExecutorState {
                &mut self.0.state
            }

            fn set_reference_repository(
                &mut self,
                reference_repository: Arc<dyn AbstractReferenceRepository>,
            ) {
                self.0.set_reference_repository(reference_repository);
            }

            fn execute<'a>(
                &'a self,
                fixtures: &'a [Arc<dyn FixtureInterface>],
                append: bool,
            ) -> BoxFuture<'a, Result<(), Thrown>> {
                Box::pin(self.run(fixtures, append))
            }
        }
    };
}

orm_executor! {
    /// `Doctrine\Common\DataFixtures\Executor\ORMExecutor`: executes data
    /// fixtures in one transaction.
    OrmExecutor
}

orm_executor! {
    /// `Doctrine\Common\DataFixtures\Executor\MultipleTransactionORMExecutor`:
    /// executes the purge and each data fixture in its own transaction.
    MultipleTransactionOrmExecutor
}

orm_executor! {
    /// `Doctrine\Common\DataFixtures\Executor\DryRunORMExecutor`: allows to
    /// execute (and indirectly, print) SQL statements without actually
    /// committing them to the database.
    DryRunOrmExecutor
}

impl OrmExecutor {
    async fn run(
        &self,
        fixtures: &[Arc<dyn FixtureInterface>],
        append: bool,
    ) -> Result<(), Thrown> {
        self.0
            .em
            .wrap_in_transaction(|em| async move {
                if !append {
                    self.purge().await?;
                }

                let manager = object_manager_of(em);
                for fixture in fixtures {
                    self.load(&manager, &**fixture).await?;
                }
                Ok(())
            })
            .await
    }
}

impl MultipleTransactionOrmExecutor {
    async fn run(
        &self,
        fixtures: &[Arc<dyn FixtureInterface>],
        append: bool,
    ) -> Result<(), Thrown> {
        let em = &self.0.em;
        if !append {
            em.wrap_in_transaction(|_| self.purge()).await?;
        }

        for fixture in fixtures {
            em.wrap_in_transaction(|em| async move {
                self.load(&object_manager_of(em), &**fixture).await
            })
            .await?;
        }
        Ok(())
    }
}

impl DryRunOrmExecutor {
    async fn run(
        &self,
        fixtures: &[Arc<dyn FixtureInterface>],
        append: bool,
    ) -> Result<(), Thrown> {
        let em = &self.0.em;
        em.begin_transaction().await?;
        let result = self.load_all(fixtures, append).await;
        em.rollback().await?;
        em.close();
        result
    }

    async fn load_all(
        &self,
        fixtures: &[Arc<dyn FixtureInterface>],
        append: bool,
    ) -> Result<(), Thrown> {
        if !append {
            self.purge().await?;
        }

        let manager = object_manager_of(Arc::clone(&self.0.em));
        for fixture in fixtures {
            self.load(&manager, &**fixture).await?;
        }
        self.0.em.flush().await
    }
}
