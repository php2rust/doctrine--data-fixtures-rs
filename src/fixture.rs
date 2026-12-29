//! The interfaces of fixture classes, and `AbstractFixture`.
//!
//! PHP asks a fixture `instanceof OrderedFixtureInterface`; here a fixture
//! answers with `as_ordered()`, `as_dependent()` and `as_shared()`.
//!
//! Upstream: doctrine/data-fixtures src/FixtureInterface.php src/OrderedFixtureInterface.php src/DependentFixtureInterface.php
//! Upstream: doctrine/data-fixtures src/SharedFixtureInterface.php src/AbstractFixture.php

#![expect(
    clippy::disallowed_types,
    reason = "the manager and the reference repository are PHP objects, shared by all the fixtures"
)]

use std::any::type_name;
use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Object, Thrown};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;

use crate::reference_repository::AbstractReferenceRepository;

/// `Doctrine\Common\DataFixtures\FixtureInterface`: the contract of
/// fixture classes.
pub trait FixtureInterface: Send + Sync {
    /// `$fixture::class`: the class name the fixture is known by in the
    /// loader and in `getDependencies()`. The default is the Rust type's
    /// name.
    fn class(&self) -> &str {
        type_name::<Self>()
    }

    /// Loads data fixtures with the passed object manager.
    ///
    /// The methods of `ObjectManager` finish at once, which only
    /// synchronous database drivers do; `entity_manager_of()` of the ORM
    /// port gives the entity manager, whose methods can be awaited.
    /// `document_manager_of()` of the PHPCR ODM port gives the document
    /// manager.
    fn load<'a>(&'a self, manager: &'a Arc<dyn ObjectManager>)
    -> BoxFuture<'a, Result<(), Thrown>>;

    /// `$fixture instanceof OrderedFixtureInterface`.
    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        None
    }

    /// `$fixture instanceof DependentFixtureInterface`.
    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        None
    }

    /// `$fixture instanceof SharedFixtureInterface`.
    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        None
    }
}

/// `Doctrine\Common\DataFixtures\OrderedFixtureInterface`: implemented by
/// fixtures which need a specific order when they are loaded by a
/// directory scan, for example.
pub trait OrderedFixtureInterface {
    /// The order of this fixture.
    fn get_order(&self) -> i64;
}

/// `Doctrine\Common\DataFixtures\DependentFixtureInterface`: implemented
/// by fixtures which depend on other fixtures.
pub trait DependentFixtureInterface {
    /// The fixture classes on which the implementing class depends.
    fn get_dependencies(&self) -> Vec<String>;
}

/// `Doctrine\Common\DataFixtures\SharedFixtureInterface`: implemented by
/// fixtures which share references with other fixture classes in order to
/// maintain relation mapping.
pub trait SharedFixtureInterface {
    /// Gives the fixture the executor's reference repository.
    fn set_reference_repository(&self, reference_repository: Arc<dyn AbstractReferenceRepository>);
}

/// `Doctrine\Common\DataFixtures\AbstractFixture`: helps to manage
/// references between fixture classes in order to set relations among
/// other fixtures.
///
/// A fixture keeps one as a field and returns it from
/// [`FixtureInterface::as_shared`].
#[derive(Default)]
pub struct AbstractFixture {
    reference_repository: RwLock<Option<Arc<dyn AbstractReferenceRepository>>>,
}

impl AbstractFixture {
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards one assignment: PHP has no locks to poison"
    )]
    fn get_reference_repository(&self) -> Result<Arc<dyn AbstractReferenceRepository>, Thrown> {
        self.reference_repository
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| {
                Thrown::new(
                    "AssertionError",
                    "assert($this->referenceRepository !== null)",
                    1,
                )
            })
    }

    /// Sets the reference entry identified by `name` and referenced to the
    /// managed `object`. If `name` already is set, it overrides it.
    ///
    /// # Errors
    ///
    /// What the repository throws; an `AssertionError` before the fixture
    /// has one.
    pub fn set_reference(&self, name: &str, object: &Object) -> Result<(), Thrown> {
        self.get_reference_repository()?.set_reference(name, object)
    }

    /// Sets the reference entry identified by `name` and referenced to the
    /// managed `object`.
    ///
    /// # Errors
    ///
    /// A `BadMethodCallException` if the repository already has a reference
    /// by `name`, and the errors of [`Self::set_reference`].
    pub fn add_reference(&self, name: &str, object: &Object) -> Result<(), Thrown> {
        self.get_reference_repository()?.add_reference(name, object)
    }

    /// Loads an object using the stored reference named by `name`.
    ///
    /// # Errors
    ///
    /// An `OutOfBoundsException` if there is no such reference, and the
    /// errors of [`Self::set_reference`].
    pub async fn get_reference(&self, name: &str, class: &str) -> Result<Object, Thrown> {
        let repository = self.get_reference_repository()?;
        repository.get_reference(name, class).await
    }

    /// Checks if an object is stored using the reference named by `name`.
    ///
    /// # Errors
    ///
    /// An `AssertionError` before the fixture has a repository.
    pub fn has_reference(&self, name: &str, class: &str) -> Result<bool, Thrown> {
        Ok(self.get_reference_repository()?.has_reference(name, class))
    }
}

impl SharedFixtureInterface for AbstractFixture {
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards one assignment: PHP has no locks to poison"
    )]
    fn set_reference_repository(&self, reference_repository: Arc<dyn AbstractReferenceRepository>) {
        *self
            .reference_repository
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(reference_repository);
    }
}
