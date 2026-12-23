# Doctrine Data Fixtures

Private workspace crate: a port of `doctrine/data-fixtures` 2.2.1
(`bf7ac3a0`), the parts for the ORM. MIT; the upstream source and tests are
copyright their authors (LICENSE-UPSTREAM). Unofficial, not affiliated with
or endorsed by Doctrine.

```rust
use php2rust_doctrine_data_fixtures::executor::{AbstractExecutor, OrmExecutor};
use php2rust_doctrine_data_fixtures::purger::OrmPurger;
use php2rust_doctrine_data_fixtures::{AbstractLoader, Loader};

let mut loader = Loader::new();
loader.add_fixture(Arc::new(UserFixture::default()))?;
let purger = Arc::new(OrmPurger::new(None, Vec::new()));
let executor = OrmExecutor::new(em, Some(purger));
executor.execute(&loader.get_fixtures()?, false).await?;
```

| Contract | Source | Evidence |
|---|---|---|
| `FixtureInterface`, `OrderedFixtureInterface`, `DependentFixtureInterface`, `SharedFixtureInterface`, `AbstractFixture` | `src/*Fixture*.php` | FixtureTest 1 of 1, and through the tests below |
| `Loader`: from a directory, from a file, by number and by dependencies | `src/Loader.php` | LoaderTest 3 of 3, OrderedFixtureTest 1 of 1, DependentFixtureTest 8 of 8 |
| `ReferenceRepository`, `ProxyReferenceRepository`, `ORMReferenceListener` | `src/*ReferenceRepository.php`, `src/Event/Listener/ORMReferenceListener.php` | ReferenceRepositoryTest 13 of 13, ProxyReferenceRepositoryTest 5 of 5 |
| `AbstractExecutor`, `ORMExecutor`, `MultipleTransactionORMExecutor`, `DryRunORMExecutor` | `src/Executor/` | AbstractExecutorTest 2 of 2, ORMExecutorTest 8 of 8, ORMExecutorSharedFixtureTest 2 of 2, DryRunORMExecutorTest 3 of 3 |
| `ORMPurger` | `src/Purger/ORMPurger.php` | ORMPurgerTest 5 of 5, ORMPurgerExcludeTest 2 of 2 |
| `TopologicalSorter`, `Vertex` | `src/Sorter/` | TopologicalSorterTest 6 of 6, VertexTest 1 of 1 |

Not ported yet (`pending` in the ledgers): the MongoDB classes and the PHPCR
classes, with MongoDBPurgerTest (2 tests) and PHPCRExecutorTest (5 tests).
They need the MongoDB ODM and PHPCR ODM; this port does not use a port of
either.

Differences:

- The crate depends on the ORM port. In PHP the ORM is optional, but
  `ReferenceRepository` needs an object manager with a unit of work, and the
  ORM's is the only one here. Another manager gives PHP's error for the
  undefined method `getUnitOfWork()`.
- What reaches the database is `async`: `load()` of a fixture, `purge()`,
  `execute()`, `getReference()`. In a fixture, the methods of
  `ObjectManager` finish at once, which only synchronous drivers (SQLite)
  can do; with another driver, take the entity manager with
  `entity_manager_of()` of the ORM port and await its methods.
- PHP asks a fixture `instanceof`; here it answers with `as_ordered()`,
  `as_dependent()` and `as_shared()`. An `AbstractFixture` is a field, not a
  parent class.
- `Loader` does not include files. `loader::register_fixture()` declares a
  fixture class with its file and its constructor.
- `getFixtures()` returns a list. PHP's keys are the class names when no
  fixture is ordered or dependent.
- `unserialize()` makes only the identifier classes given to
  `with_identity_classes()`.
