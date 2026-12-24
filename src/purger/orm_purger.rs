//! `ORMPurger`: purges databases of data before reloading data fixtures.
//!
//! Upstream: doctrine/data-fixtures src/Purger/ORMPurger.php

#![expect(
    clippy::disallowed_types,
    reason = "the entity manager and its metadata are PHP objects, shared with the executor"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_doctrine_dbal::ParameterTypes;
use php2rs_doctrine_dbal::platforms::AbstractPlatform;
use php2rs_doctrine_dbal::schema::Identifier;
use php2rs_doctrine_orm::entity_manager_interface::{BoxFuture, EntityManagerInterface};
use php2rs_doctrine_orm::exception::from_dbal;
use php2rs_doctrine_orm::mapping::ClassMetadata;
use php2rs_doctrine_persistence::mapping::AbstractClassMetadataFactory;

use super::{OrmPurgerInterface, PurgerInterface};
use crate::sorter::TopologicalSorter;

/// If the purge should be done through DELETE or TRUNCATE statements.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PurgeMode {
    /// `ORMPurger::PURGE_MODE_DELETE`.
    #[default]
    Delete = 1,
    /// `ORMPurger::PURGE_MODE_TRUNCATE`.
    Truncate = 2,
}

struct State {
    em: Option<Arc<dyn EntityManagerInterface>>,
    purge_mode: PurgeMode,
    cached_sql_statements: Option<Vec<String>>,
}

/// `Doctrine\Common\DataFixtures\Purger\ORMPurger`.
pub struct OrmPurger {
    state: Mutex<State>,
    /// Table/view names to be excluded from purge.
    excluded: Vec<String>,
}

/// A class of the commit order in `sorter`, if it is not there yet.
fn add_class(sorter: &mut TopologicalSorter, class: &Arc<ClassMetadata>) -> String {
    let name = class.read().get_name().to_owned();
    if !sorter.has_node(&name) {
        sorter.add_node(&name, Arc::clone(class));
    }
    name
}

impl OrmPurger {
    /// `new ORMPurger($em, $excluded)`: the entity manager used for
    /// persistence, and the table/view names to be excluded from the purge.
    #[must_use]
    pub const fn new(em: Option<Arc<dyn EntityManagerInterface>>, excluded: Vec<String>) -> Self {
        Self {
            state: Mutex::new(State {
                em,
                purge_mode: PurgeMode::Delete,
                cached_sql_statements: None,
            }),
            excluded,
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards single assignments: PHP has no locks to poison"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the purge mode.
    pub fn set_purge_mode(&self, mode: PurgeMode) {
        let mut state = self.state();
        state.purge_mode = mode;
        state.cached_sql_statements = None;
    }

    /// Gets the purge mode.
    #[must_use]
    pub fn get_purge_mode(&self) -> PurgeMode {
        self.state().purge_mode
    }

    /// The private `$excluded`, as upstream's tests read it.
    #[doc(hidden)]
    #[must_use]
    pub fn excluded(&self) -> &[String] {
        &self.excluded
    }

    /// Retrieves the `EntityManagerInterface` instance this purger instance
    /// is using.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the purger has none.
    pub fn get_object_manager(&self) -> Result<Arc<dyn EntityManagerInterface>, Thrown> {
        self.state().em.clone().ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "Doctrine\\Common\\DataFixtures\\Purger\\ORMPurger::getObjectManager(): Return value must be of type Doctrine\\ORM\\EntityManagerInterface, null returned",
                0,
            )
        })
    }

    /// `$this->em` where a method is called on it.
    fn em(&self) -> Result<Arc<dyn EntityManagerInterface>, Thrown> {
        self.state().em.clone().ok_or_else(|| {
            Thrown::new(
                "Error",
                "Call to a member function getConnection() on null",
                0,
            )
        })
    }

    /// `getPurgeStatements()` (private upstream).
    #[doc(hidden)]
    pub fn get_purge_statements(
        &self,
        em: &Arc<dyn EntityManagerInterface>,
    ) -> Result<Vec<String>, Thrown> {
        let mode = {
            let state = self.state();
            if let Some(statements) = &state.cached_sql_statements {
                return Ok(statements.clone());
            }
            state.purge_mode
        };

        let mut classes = em.get_metadata_factory().get_all_metadata()?;
        classes.retain(|metadata| {
            let metadata = metadata.read();
            !metadata.is_mapped_superclass && !metadata.is_embedded_class
        });

        let commit_order = Self::get_commit_order(em, &classes)?;

        // Get platform parameters
        let platform = em.get_platform();

        // Drop association tables first
        let mut ordered_tables = Self::get_association_tables(em, &commit_order, platform);

        // Drop tables in reverse commit order
        for class in commit_order.iter().rev() {
            {
                let class = class.read();
                if class.is_embedded_class
                    || class.is_mapped_superclass
                    || (class.is_inheritance_type_single_table()
                        && class.name != class.root_entity_name)
                {
                    continue;
                }
            }

            ordered_tables.push(Self::get_table_name(em, class, platform));
        }

        let schema_assets_filter = em
            .get_connection()
            .get_configuration()
            .get_schema_assets_filter();

        let mut statements = Vec::new();
        for table in ordered_tables {
            // If the table is excluded, skip it as well
            // Support schema asset filters as presented in
            if self.excluded.contains(&table) || !schema_assets_filter(&table) {
                continue;
            }

            statements.push(match mode {
                PurgeMode::Delete => Self::get_delete_from_table_sql(&table, platform)?,
                PurgeMode::Truncate => platform.get_truncate_table_sql(&table, true),
            });
        }

        self.state().cached_sql_statements = Some(statements.clone());
        Ok(statements)
    }

    fn get_commit_order(
        em: &Arc<dyn EntityManagerInterface>,
        classes: &[Arc<ClassMetadata>],
    ) -> Result<Vec<Arc<ClassMetadata>>, Thrown> {
        let mut sorter = TopologicalSorter::default();

        for class in classes {
            let name = add_class(&mut sorter, class);
            let (parent_classes, target_entities) = {
                let class = class.read();
                let targets: Vec<String> = class
                    .association_mappings
                    .iter()
                    .filter(|(_, assoc)| assoc.is_owning_side())
                    .map(|(_, assoc)| assoc.target_entity.clone())
                    .collect();
                (class.parent_classes.clone(), targets)
            };

            // $class before its parents
            for parent_class in &parent_classes {
                let parent_name = add_class(&mut sorter, &em.get_class_metadata(parent_class)?);
                sorter.add_dependency(&name, &parent_name)?;
            }

            for target_entity in &target_entities {
                let target_class = em.get_class_metadata(target_entity)?;
                let target_name = add_class(&mut sorter, &target_class);

                // add dependency ($targetClass before $class)
                sorter.add_dependency(&target_name, &name)?;

                // parents of $targetClass before $class, too
                let parent_classes = target_class.read().parent_classes.clone();
                for parent_class in &parent_classes {
                    let parent_name = add_class(&mut sorter, &em.get_class_metadata(parent_class)?);
                    sorter.add_dependency(&parent_name, &name)?;
                }
            }
        }

        let mut commit_order = sorter.sort()?;
        commit_order.reverse();
        Ok(commit_order)
    }

    /// `getAssociationTables($classes, $platform)` (private upstream).
    #[doc(hidden)]
    pub fn get_association_tables(
        em: &Arc<dyn EntityManagerInterface>,
        classes: &[Arc<ClassMetadata>],
        platform: &dyn AbstractPlatform,
    ) -> Vec<String> {
        let quote_strategy = em.get_configuration().get_quote_strategy();
        classes
            .iter()
            .flat_map(|class| {
                let class = class.read();
                class
                    .association_mappings
                    .iter()
                    .filter(|(_, assoc)| assoc.is_many_to_many_owning_side())
                    .map(|(_, assoc)| quote_strategy.get_join_table_name(assoc, &class, platform))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// `getTableName($class, $platform)` (private upstream).
    #[doc(hidden)]
    pub fn get_table_name(
        em: &Arc<dyn EntityManagerInterface>,
        class: &ClassMetadata,
        platform: &dyn AbstractPlatform,
    ) -> String {
        em.get_configuration()
            .get_quote_strategy()
            .get_table_name(&class.read(), platform)
    }

    /// `getDeleteFromTableSQL($tableName, $platform)` (private upstream).
    #[doc(hidden)]
    pub fn get_delete_from_table_sql(
        table_name: &str,
        platform: &dyn AbstractPlatform,
    ) -> Result<String, Thrown> {
        let identifier = Identifier::new(table_name, false)
            .get_object_name()
            .map_err(|e| from_dbal(&e))?
            .to_sql(platform);
        Ok(format!("DELETE FROM {identifier}"))
    }
}

impl PurgerInterface for OrmPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move {
            let em = self.em()?;
            for statement in self.get_purge_statements(&em)? {
                em.get_connection()
                    .execute_statement(&statement, &PhpArray::new(), &ParameterTypes::default())
                    .await
                    .map_err(|e| from_dbal(&e))?;
            }
            Ok(())
        })
    }
}

impl OrmPurgerInterface for OrmPurger {
    fn set_entity_manager(&self, em: Arc<dyn EntityManagerInterface>) {
        let mut state = self.state();
        state.em = Some(em);
        state.cached_sql_statements = None;
    }
}
