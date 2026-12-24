//! `ProxyReferenceRepository`: lets fixture references and identities be
//! persisted when cached data fixtures are pre-loaded.
//!
//! Upstream: doctrine/data-fixtures src/ProxyReferenceRepository.php

#![expect(
    clippy::disallowed_types,
    reason = "the manager is a PHP object, shared by the executor and the fixtures"
)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, try_serialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, error_handler};
use php2rs_doctrine_persistence::ObjectManager;

use crate::reference_repository::{AbstractReferenceRepository, ReferenceRepository};

/// The key of the serialized array.
const IDENTITIES_BY_CLASS: &str = "identitiesByClass";

/// `Doctrine\Common\DataFixtures\ProxyReferenceRepository`.
pub struct ProxyReferenceRepository {
    repository: ReferenceRepository,
    classes: Classes,
}

impl ProxyReferenceRepository {
    /// `new ProxyReferenceRepository($manager)`.
    #[must_use]
    pub fn new(manager: Arc<dyn ObjectManager>) -> Self {
        Self {
            repository: ReferenceRepository::new(manager),
            classes: Classes::new(),
        }
    }

    /// The classes of the identifiers that are objects:
    /// [`Self::unserialize`] makes them again. PHP finds them by their
    /// names.
    #[must_use]
    pub fn with_identity_classes(mut self, classes: Classes) -> Self {
        self.classes = classes;
        self
    }

    /// `serialize()`: serializes the reference repository.
    ///
    /// # Errors
    ///
    /// The exception for an identifier that cannot be serialized.
    pub fn serialize(&self) -> Result<PhpString, Thrown> {
        let mut data = PhpArray::new();
        data.insert(
            IDENTITIES_BY_CLASS,
            Value::Array(self.get_identities_by_class()),
        );
        try_serialize(&Value::Array(data))
    }

    /// `unserialize($serializedData)`: unserializes the reference
    /// repository.
    ///
    /// # Errors
    ///
    /// What the manager throws for a class or an identifier.
    pub async fn unserialize(&self, serialized_data: &[u8]) -> Result<(), Thrown> {
        let constants = Registry::empty();
        let data = Unserializer::new(&self.classes, &constants).unserialize(serialized_data)?;
        let Some(Value::Array(data)) = data else {
            return Ok(());
        };
        let Some(Value::Array(identities_by_class)) = data.get(&Key::from(IDENTITIES_BY_CLASS))
        else {
            return Ok(());
        };

        for (class, identities) in identities_by_class.iter() {
            let class = String::from_utf8_lossy(&class.bytes()).into_owned();
            let Value::Array(identities) = identities else {
                continue;
            };
            for (name, identity) in identities.iter() {
                let name = String::from_utf8_lossy(&name.bytes()).into_owned();
                let reference = self
                    .repository
                    .unit_of_work_manager()?
                    .get_reference(&class, identity.clone())
                    .await?
                    .ok_or_else(|| {
                        Thrown::new(
                            "TypeError",
                            "Doctrine\\Common\\DataFixtures\\ReferenceRepository::setReference(): Argument #2 ($reference) must be of type object, null given",
                            0,
                        )
                    })?;
                self.set_reference(&name, &reference)?;
                self.set_reference_identity(&name, identity.clone(), &class);
            }
        }
        Ok(())
    }

    /// `load($baseCacheName)`: loads the data fixture reference repository;
    /// `false` when its file does not exist.
    ///
    /// # Errors
    ///
    /// The errors of [`Self::unserialize`].
    pub async fn load(&self, base_cache_name: &str) -> Result<bool, Thrown> {
        let filename = format!("{base_cache_name}.ser");
        if !Path::new(&filename).exists() {
            return Ok(false);
        }

        let serialized_data = match fs::read(&filename) {
            Ok(data) => data,
            Err(e) => {
                error_handler::warning(format!(
                    "file_get_contents({filename}): Failed to open stream: {e}"
                ))?;
                return Ok(false);
            }
        };

        self.unserialize(&serialized_data).await?;
        Ok(true)
    }

    /// `save($baseCacheName)`: saves the data fixture reference repository.
    /// A file that cannot be written is a PHP warning.
    ///
    /// # Errors
    ///
    /// The errors of [`Self::serialize`].
    pub fn save(&self, base_cache_name: &str) -> Result<(), Thrown> {
        let serialized_data = self.serialize()?;
        let filename = format!("{base_cache_name}.ser");
        if let Err(e) = fs::write(&filename, serialized_data.as_bytes()) {
            error_handler::warning(format!(
                "file_put_contents({filename}): Failed to open stream: {e}"
            ))?;
        }
        Ok(())
    }
}

impl AbstractReferenceRepository for ProxyReferenceRepository {
    fn repository(&self) -> &ReferenceRepository {
        &self.repository
    }
}
