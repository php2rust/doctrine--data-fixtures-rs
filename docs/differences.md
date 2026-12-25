# Differences from PHP

This is the complete list of the known differences between `php2rs-data-fixtures` and
`doctrine/data-fixtures` 2.3.0. Each one has its reason, and the test that fixes the behaviour
of the port. "Types" in the last column means that the compiler enforces it.

Review: tests and source compared with the PHP source on 2026-12-24
(`parity/ported-test-audit.tsv`). Approved by the owner on 2026-12-25.

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | `doctrine/orm` is optional | The crate always depends on the ORM port. The MongoDB ODM is the Cargo feature `mongodb-odm`, and the PHPCR ODM is `phpcr-odm` | `ReferenceRepository` needs an object manager with a unit of work. A manager of another kind gives the error of PHP for the undefined method `getUnitOfWork()` | `data_fixtures_vectors.rs::another_manager_has_no_unit_of_work` |
| 2 | `load()`, `purge()`, `execute()` and `getReference()` wait for the database | They are `async`. In a fixture, the methods of `ObjectManager` finish at once, which only the synchronous SQLite drivers can do; with another driver, take the entity manager with `entity_manager_of()` and await its methods | The DBAL port is asynchronous | `orm_executor_test.rs`, `orm_purger_exclude_test.rs` |
| 3 | `MongoDBExecutor` and `MongoDBPurger` work everywhere | Their futures finish at the first poll and must run outside a Tokio runtime | The MongoDB driver is synchronous and refuses to block inside a runtime | `mongodb_purger_test.rs::executor_loads_fixtures_and_references` |
| 4 | The type of a fixture is asked with `instanceof` | The fixture answers with `as_ordered()`, `as_dependent()` and `as_shared()` | A Rust trait object cannot be asked for another trait | `data_fixtures_vectors.rs::loader` |
| 5 | A fixture inherits `AbstractFixture` | It has an `AbstractFixture` as a field | Rust has no class inheritance | `orm_executor_shared_fixture_test.rs` |
| 6 | `Loader` includes the PHP files of a directory and makes the classes it finds | `loader::register_fixture()` declares a fixture class with its file and its constructor. The loader finds the declared classes of the files. For a class declared without a constructor, the message of the `ArgumentCountError` stops before the file, the line and the number of arguments | Rust cannot compile a file at run time, or make an object from a class name | `loader_test.rs` |
| 7 | `getFixtures()` has the class names as keys when no fixture is ordered or dependent, and numbers otherwise | It returns a list, in the same order | Only the order is used | `data_fixtures_vectors.rs::loader` |
| 8 | `unserialize()` makes objects of any class in an identity | It makes objects only of the classes given to `with_identity_classes()` | Rust cannot make an object from a class name | `proxy_reference_repository_test.rs` |
| 9 | `PHPCRExecutor` asks the document manager with `method_exists()` for a method `transactional()`. The manager of the ODM does not have it | A manager that has the method implements `TransactionalInterface`, and the program gives it to `with_transactional()` | Rust cannot ask an object for a method by its name | `phpcr_executor_test.rs` |
