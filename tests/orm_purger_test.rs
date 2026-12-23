//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/Purger/ORMPurgerTest.php

use php2rust_doctrine_data_fixtures::purger::OrmPurger;

use crate::common::entities::{GROUP, GROUP_WITH_SCHEMA, QUOTED, USER, USER_WITH_SCHEMA};
use crate::common::sqlite_entity_manager;

/// `getAssociationTables()` for one class.
async fn association_tables(class: &str) -> Vec<String> {
    let em = sqlite_entity_manager().await;
    let metadata = em.get_class_metadata(class).unwrap();
    OrmPurger::get_association_tables(&em, &[metadata], em.get_platform())
}

/// `getTableName()`, and `getDeleteFromTableSQL()` with its result.
async fn table_name_and_delete(class: &str) -> (String, String) {
    let em = sqlite_entity_manager().await;
    let metadata = em.get_class_metadata(class).unwrap();
    let table_name = OrmPurger::get_table_name(&em, &metadata, em.get_platform());
    let sql = OrmPurger::get_delete_from_table_sql(&table_name, em.get_platform()).unwrap();
    (table_name, sql)
}

#[tokio::test]
async fn testGetAssociationTables() {
    assert_eq!(association_tables(USER).await[0], "readers.author_reader");
}

#[tokio::test]
async fn testGetAssociationTablesQuoted() {
    assert_eq!(association_tables(QUOTED).await[0], "\"INSERT\"");
}

#[tokio::test]
async fn testTableNameWithSchema() {
    let (table_name, _) = table_name_and_delete(USER_WITH_SCHEMA).await;
    assert!(table_name.starts_with("test_schema"), "{table_name}");
}

#[tokio::test]
async fn testGetDeleteFromTableSQL() {
    let (_, sql) = table_name_and_delete(GROUP).await;
    assert_eq!(sql, "DELETE FROM \"Group\"");
}

#[tokio::test]
async fn testGetDeleteFromTableSQLWithSchema() {
    let (_, sql) = table_name_and_delete(GROUP_WITH_SCHEMA).await;
    assert_eq!(sql, "DELETE FROM \"test_schema\".\"group\"");
}
