# Doctrine Data Fixtures

Private workspace crate: a port of `doctrine/data-fixtures` 2.2.1
(`bf7ac3a0`): the parts for the ORM, and with the `mongodb-odm` cargo
feature the parts for the MongoDB ODM, and with `phpcr-odm` those for the
PHPCR ODM. MIT; the upstream source and tests are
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
| `MongoDBReferenceListener`, `MongoDBExecutor`, `MongoDBPurger`, `MongoDBPurgeMode` (feature `mongodb-odm`) | `src/Event/Listener/MongoDBReferenceListener.php`, `src/Executor/MongoDBExecutor.php`, `src/Purger/MongoDB*.php` | MongoDBPurgerTest 2 of 2, on a server |
| `PHPCRExecutor`, `PHPCRPurger`, `PHPCRPurgerInterface` (feature `phpcr-odm`) | `src/Executor/PHPCRExecutor.php`, `src/Purger/PHPCR*.php` | PHPCRExecutorTest 5 of 5; PHP and the port give the same answers on Jackalope |
| `TopologicalSorter`, `Vertex` | `src/Sorter/` | TopologicalSorterTest 6 of 6, VertexTest 1 of 1 |

The MongoDB tests run on the server of `DOCTRINE_MONGODB_SERVER` and are
skipped without it:

```sh
docker run -d --rm -p 127.0.0.1:27017:27017 mongo:7.0
DOCTRINE_MONGODB_SERVER=mongodb://127.0.0.1:27017 cargo test --features mongodb-odm mongodb
```

`tests/data_fixtures_vectors.rs` compares the port with PHP 8.4.27: 600 random
sets of fixtures in the `Loader`, 400 random graphs in the `TopologicalSorter`,
the SQL of `ORMPurger` and `ProxyReferenceRepository::serialize()`.
`tests/phpcr_executor_test.rs` compares the executor, the purger and the
references for PHPCR (`scripts/record.sh`).

The differences from PHP, with their reasons and tests, are in
[differences.md](differences.md).
