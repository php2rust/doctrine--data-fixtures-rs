//! `ReferenceRepository`: manages references for fixtures in order to
//! easily support the relations between fixtures.
//!
//! A PHP subclass overrides its methods: here they are the provided
//! methods of [`AbstractReferenceRepository`], over the state of
//! [`ReferenceRepository`].
//!
//! Upstream: doctrine/data-fixtures src/ReferenceRepository.php

#![expect(
    clippy::disallowed_types,
    reason = "the manager and the repository are PHP objects, shared by the executor and the fixtures"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use php2rs_doctrine_orm::entity_manager_interface::{
    BoxFuture, EntityManagerInterface, entity_manager_of,
};
use php2rs_doctrine_persistence::ObjectManager;
#[cfg(feature = "phpcr-odm")]
use php2rs_doctrine_phpcr_odm::DocumentManagerInterface as PhpcrDocumentManagerInterface;
#[cfg(feature = "mongodb-odm")]
use php2rust_doctrine_mongodb_odm::document_manager::{DocumentManager, document_manager_of};

/// The two lists, by class name and then by reference name.
#[derive(Default)]
struct State {
    /// The named references to the fixture objects gathered during fixture
    /// loading.
    references_by_class: PhpArray,
    /// The identifiers stored for references: if a reference gets no longer
    /// managed, a proxy referenced by this identity is used.
    identities_by_class: PhpArray,
}

/// `$array[$class][$name] = $value`.
fn set(array: &mut PhpArray, class: &str, name: &str, value: Value) {
    let class = Key::from(class);
    if let Some(Value::Array(names)) = array.get_mut(&class) {
        names.insert(name, value);
        return;
    }
    let mut names = PhpArray::new();
    names.insert(name, value);
    array.insert(class, Value::Array(names));
}

fn names<'a>(array: &'a PhpArray, class: &str) -> Option<&'a PhpArray> {
    match array.get(&Key::from(class)) {
        Some(Value::Array(names)) => Some(names),
        _ => None,
    }
}

/// `Doctrine\Common\DataFixtures\ReferenceRepository`.
pub struct ReferenceRepository {
    state: Mutex<State>,
    manager: Arc<dyn ObjectManager>,
}

impl ReferenceRepository {
    /// `new ReferenceRepository($manager)`.
    #[must_use]
    pub fn new(manager: Arc<dyn ObjectManager>) -> Self {
        Self {
            state: Mutex::default(),
            manager,
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards single changes of the lists: PHP has no locks to poison"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The manager with a unit of work: `ObjectManager` has no
    /// `getUnitOfWork()`.
    pub(crate) fn unit_of_work_manager(&self) -> Result<UnitOfWorkManager, Thrown> {
        if let Some(em) = entity_manager_of(Arc::clone(&self.manager)) {
            return Ok(UnitOfWorkManager::Orm(em));
        }
        #[cfg(feature = "mongodb-odm")]
        if let Some(dm) = document_manager_of(Arc::clone(&self.manager)) {
            return Ok(UnitOfWorkManager::MongoDb(dm));
        }
        #[cfg(feature = "phpcr-odm")]
        if let Some(dm) = phpcr_document_manager_of(Arc::clone(&self.manager)) {
            return Ok(UnitOfWorkManager::Phpcr(dm));
        }
        Err(Thrown::new(
            "Error",
            "Call to undefined method Doctrine\\Persistence\\ObjectManager::getUnitOfWork()",
            0,
        ))
    }
}

/// A manager whose unit of work the repository can ask.
pub(crate) enum UnitOfWorkManager {
    Orm(Arc<dyn EntityManagerInterface>),
    #[cfg(feature = "mongodb-odm")]
    MongoDb(Arc<DocumentManager>),
    #[cfg(feature = "phpcr-odm")]
    Phpcr(Arc<dyn PhpcrDocumentManagerInterface>),
}

/// The document manager of the PHPCR ODM behind an `ObjectManager`.
#[cfg(feature = "phpcr-odm")]
fn phpcr_document_manager_of(
    manager: Arc<dyn ObjectManager>,
) -> Option<Arc<dyn PhpcrDocumentManagerInterface>> {
    manager
        .into_any()?
        .downcast::<Arc<dyn PhpcrDocumentManagerInterface>>()
        .ok()
        .map(|dm| *dm)
}

impl UnitOfWorkManager {
    /// `$uow->isInIdentityMap($reference)`, or `contains()` of the PHPCR
    /// ODM.
    fn is_in_identity_map(&self, reference: &Object) -> Result<bool, Thrown> {
        match self {
            Self::Orm(em) => em.get_unit_of_work().is_in_identity_map(reference),
            #[cfg(feature = "mongodb-odm")]
            Self::MongoDb(dm) => dm.get_unit_of_work().is_in_identity_map(reference),
            #[cfg(feature = "phpcr-odm")]
            Self::Phpcr(dm) => Ok(dm.get_unit_of_work().contains(reference)),
        }
    }

    /// `$uow->getEntityIdentifier($reference)`, or the ODM's
    /// `getDocumentIdentifier()`, or `getDocumentId()` of the PHPCR ODM.
    fn get_identifier(&self, reference: &Object) -> Result<Value, Thrown> {
        match self {
            Self::Orm(em) => Ok(Value::Array(
                em.get_unit_of_work().get_entity_identifier(reference)?,
            )),
            #[cfg(feature = "mongodb-odm")]
            Self::MongoDb(dm) => Ok(dm.get_unit_of_work().get_document_identifier(reference)),
            #[cfg(feature = "phpcr-odm")]
            Self::Phpcr(dm) => dm
                .get_unit_of_work()
                .get_document_id(reference)
                .map(Value::from),
        }
    }

    /// `$manager->getReference($class, $identity)`.
    pub(crate) async fn get_reference(
        &self,
        class: &str,
        identity: Value,
    ) -> Result<Option<Object>, Thrown> {
        match self {
            Self::Orm(em) => em.get_reference(class, identity).await,
            #[cfg(feature = "mongodb-odm")]
            Self::MongoDb(dm) => dm.get_reference(class, &identity).map(Some),
            #[cfg(feature = "phpcr-odm")]
            Self::Phpcr(dm) => {
                let path = identity
                    .to_php_string_or_stringable()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                dm.get_reference(class, &path).map(Some)
            }
        }
    }
}

/// The methods of `ReferenceRepository`, which a subclass may override.
pub trait AbstractReferenceRepository: Send + Sync {
    /// The repository a subclass extends: the lists and the manager.
    fn repository(&self) -> &ReferenceRepository;

    /// Gets the identifier of a reference: an array of the identifier
    /// fields, or the identifier of a managed `MongoDB` or PHPCR document.
    ///
    /// # Errors
    ///
    /// What the manager or its unit of work throws.
    fn get_identifier(&self, reference: &Object) -> Result<Value, Thrown> {
        // In case Reference is not yet managed in UnitOfWork
        if !self.has_identifier(reference)? {
            return self
                .get_manager()
                .get_class_metadata(reference.class())?
                .get_identifier_values(reference)
                .map(Value::Array);
        }

        self.repository()
            .unit_of_work_manager()?
            .get_identifier(reference)
    }

    /// Sets the reference entry identified by `name` and referenced to
    /// `reference`. If `name` already is set, it overrides it.
    ///
    /// # Errors
    ///
    /// What the manager throws for the class or the unit of work.
    fn set_reference(&self, name: &str, reference: &Object) -> Result<(), Thrown> {
        let class = self.get_real_class(reference.class())?;

        set(
            &mut self.repository().state().references_by_class,
            &class,
            name,
            Value::Object(reference.clone()),
        );

        if !self.has_identifier(reference)? {
            return Ok(());
        }

        // in case if reference is set after flush, store its identity
        let identifier = self.get_identifier(reference)?;
        set(
            &mut self.repository().state().identities_by_class,
            &class,
            name,
            identifier,
        );
        Ok(())
    }

    /// Stores the identifier of a reference.
    fn set_reference_identity(&self, name: &str, identity: Value, class: &str) {
        set(
            &mut self.repository().state().identities_by_class,
            class,
            name,
            identity,
        );
    }

    /// Sets the reference entry identified by `name` and referenced to the
    /// managed `object`. `name` must not be set yet.
    ///
    /// Notice: in case the identifier is generated after the record is
    /// inserted, be sure to use this method after `object` is flushed.
    ///
    /// # Errors
    ///
    /// A `BadMethodCallException` if the repository already has a reference
    /// by `name`, and the errors of [`Self::set_reference`].
    fn add_reference(&self, name: &str, object: &Object) -> Result<(), Thrown> {
        let class = self.get_real_class(object.class())?;
        if AbstractReferenceRepository::has_reference(self.repository(), name, &class) {
            return Err(Thrown::new(
                "BadMethodCallException",
                format!(
                    "Reference to \"{name}\" for class \"{class}\" already exists, use method setReference() in order to override it"
                ),
                0,
            ));
        }

        self.set_reference(name, object)
    }

    /// Loads an object using the stored reference named by `name`.
    ///
    /// # Errors
    ///
    /// An `OutOfBoundsException` if there is no such reference, and what
    /// the manager throws.
    fn get_reference<'a>(
        &'a self,
        name: &'a str,
        class: &'a str,
    ) -> BoxFuture<'a, Result<Object, Thrown>> {
        Box::pin(async move {
            let does_not_exist = || {
                Thrown::new(
                    "OutOfBoundsException",
                    format!("Reference to \"{name}\" for class \"{class}\" does not exist"),
                    0,
                )
            };
            if !self.has_reference(name, class) {
                return Err(does_not_exist());
            }

            let key = Key::from(name);
            let (reference, identity) = {
                let state = self.repository().state();
                (
                    names(&state.references_by_class, class)
                        .and_then(|names| names.get(&key)?.as_object().cloned()),
                    names(&state.identities_by_class, class)
                        .and_then(|names| names.get(&key).cloned())
                        .filter(|identity| !identity.is_null()),
                )
            };
            let reference = reference.ok_or_else(does_not_exist)?;

            let meta = self.get_manager().get_class_metadata(class)?;

            let Some(identity) = identity else {
                return Ok(reference);
            };
            if self.get_manager().contains(&reference) {
                return Ok(reference);
            }

            let reference = self
                .repository()
                .unit_of_work_manager()?
                .get_reference(&meta.get_name(), identity)
                .await?;
            // already in identity map
            set(
                &mut self.repository().state().references_by_class,
                class,
                name,
                reference.clone().map_or(Value::Null, Value::Object),
            );
            reference.ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    "Doctrine\\Common\\DataFixtures\\ReferenceRepository::getReference(): Return value must be of type object, null returned",
                    0,
                )
            })
        })
    }

    /// Checks if an object is stored using the reference named by `name`.
    fn has_reference(&self, name: &str, class: &str) -> bool {
        names(&self.repository().state().references_by_class, class)
            .and_then(|names| names.get(&Key::from(name)))
            .is_some_and(|reference| !reference.is_null())
    }

    /// Searches for reference names in the list of stored references.
    ///
    /// # Errors
    ///
    /// What the manager throws for the class.
    fn get_reference_names(&self, reference: &Object) -> Result<Vec<String>, Thrown> {
        let class = self.get_real_class(reference.class())?;
        Ok(
            names(&self.repository().state().references_by_class, &class)
                .into_iter()
                .flat_map(PhpArray::iter)
                .filter(|(_, stored)| {
                    stored
                        .as_object()
                        .is_some_and(|stored| Arc::ptr_eq(stored, reference))
                })
                .map(|(name, _)| String::from_utf8_lossy(&name.bytes()).into_owned())
                .collect(),
        )
    }

    /// Checks if the reference has its identity stored.
    fn has_identity(&self, name: &str, class: &str) -> bool {
        names(&self.repository().state().identities_by_class, class)
            .is_some_and(|names| names.contains_key(&Key::from(name)))
    }

    /// Gets all stored identities: by class name, then by reference name.
    fn get_identities_by_class(&self) -> PhpArray {
        self.repository().state().identities_by_class.clone()
    }

    /// Gets all stored references: by class name, then by reference name.
    fn get_references_by_class(&self) -> PhpArray {
        self.repository().state().references_by_class.clone()
    }

    /// Gets the object manager.
    fn get_manager(&self) -> &Arc<dyn ObjectManager> {
        &self.repository().manager
    }

    /// Gets the real class name of a reference that could be a proxy.
    ///
    /// # Errors
    ///
    /// What the manager throws for the class.
    fn get_real_class(&self, class_name: &str) -> Result<String, Thrown> {
        Ok(self
            .get_manager()
            .get_class_metadata(class_name)?
            .get_name())
    }

    /// Checks if the object has its identifier already in the unit of work
    /// (private upstream).
    #[doc(hidden)]
    fn has_identifier(&self, reference: &Object) -> Result<bool, Thrown> {
        self.repository()
            .unit_of_work_manager()?
            .is_in_identity_map(reference)
    }
}

impl AbstractReferenceRepository for ReferenceRepository {
    fn repository(&self) -> &ReferenceRepository {
        self
    }
}
