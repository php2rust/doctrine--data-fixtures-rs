//! `Doctrine\Common\DataFixtures\Exception`.
//!
//! Upstream: doctrine/data-fixtures src/Exception/CircularReferenceException.php

use php2rs_compatibility_tools::value::Thrown;

/// `Doctrine\Common\DataFixtures\Exception\CircularReferenceException`, a
/// `LogicException`.
pub const CIRCULAR_REFERENCE_EXCEPTION: &str =
    "Doctrine\\Common\\DataFixtures\\Exception\\CircularReferenceException";

pub(crate) fn circular_reference(message: String) -> Thrown {
    Thrown::new(CIRCULAR_REFERENCE_EXCEPTION, message, 0)
}
