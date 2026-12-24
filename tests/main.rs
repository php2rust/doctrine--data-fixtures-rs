//! The integration tests, one binary (Cargo.toml).
//!
//! Upstream: none

#![allow(non_snake_case, reason = "upstream's test names")]
#![allow(
    clippy::future_not_send,
    reason = "a schema tool's future is not Send, and the tests run on one thread"
)]
#![allow(
    clippy::disallowed_types,
    reason = "the tests share PHP objects with the code under test"
)]

mod common;

mod abstract_executor_test;
mod data_fixtures_vectors;
mod dependent_fixture_test;
mod dry_run_orm_executor_test;
mod fixture_test;
mod loader_test;
#[cfg(feature = "mongodb-odm")]
mod mongodb_purger_test;
mod ordered_fixture_test;
mod orm_executor_shared_fixture_test;
mod orm_executor_test;
mod orm_purger_exclude_test;
mod orm_purger_test;
#[cfg(feature = "phpcr-odm")]
mod phpcr_executor_test;
mod proxy_reference_repository_test;
mod reference_repository_test;
mod topological_sorter_test;
mod vertex_test;
