//! `Uuid` and its DBAL type.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestValueObjects/Uuid.php tests/Common/DataFixtures/TestTypes/UuidType.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_doctrine_dbal::Exception;
use php2rs_doctrine_dbal::platforms::AbstractPlatform;
use php2rs_doctrine_dbal::types::{ConversionError, Type, TypeArgument, add_type};

pub const UUID: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestValueObjects\\Uuid";

/// `Doctrine\Tests\Common\DataFixtures\TestValueObjects\Uuid`.
#[derive(Debug)]
struct Uuid {
    id: PhpString,
}

/// `new Uuid($id)`.
pub fn uuid(id: impl Into<PhpString>) -> Object {
    Arc::new(Uuid { id: id.into() })
}

/// The class for `unserialize()`, with `Uuid::__unserialize()`.
pub fn classes() -> Classes {
    let mut classes = Classes::new();
    classes.allow_with(
        UUID,
        Arc::new(|data| {
            uuid(
                data.get(&"id".into())
                    .and_then(Value::to_php_string)
                    .unwrap_or_default(),
            )
        }),
    );
    classes
}

impl PhpObject for Uuid {
    fn class(&self) -> &'static str {
        UUID
    }

    /// The property is private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        let mut data = PhpArray::new();
        data.insert("id", Value::String(self.id.clone()));
        Some(data)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.id.clone())
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::String(self.id.clone())))
    }

    fn instance_of(&self, class: &str) -> bool {
        [UUID, "Stringable", "JsonSerializable"]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
    }
}

/// `Doctrine\Tests\Common\DataFixtures\TestTypes\UuidType`.
#[derive(Debug)]
struct UuidType;

impl Type for UuidType {
    fn class(&self) -> &'static str {
        "Doctrine\\Tests\\Common\\DataFixtures\\TestTypes\\UuidType"
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        let mut column = column.clone();
        column.insert("length", Value::Int(36));
        column.insert("fixed", Value::Bool(true));
        platform.get_string_type_declaration_sql(&column)
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Ok(match value {
            Value::Null => Value::Null,
            value => Value::Object(uuid(value.to_php_string_or_stringable().unwrap())),
        })
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Ok(match value {
            Value::Null => Value::Null,
            value => Value::String(value.to_php_string_or_stringable().unwrap()),
        })
    }
}

/// `Type::addType('uuid', UuidType::class)`, once.
pub fn register_type() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| add_type("uuid", TypeArgument::Instance(Arc::new(UuidType))).unwrap());
}
