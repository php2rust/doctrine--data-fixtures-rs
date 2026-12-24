//! The entities of `TestEntity` and `TestPurgeEntity`.
//!
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestEntity/Group.php tests/Common/DataFixtures/TestEntity/GroupWithSchema.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestEntity/Link.php tests/Common/DataFixtures/TestEntity/Quoted.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestEntity/Role.php tests/Common/DataFixtures/TestEntity/User.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestEntity/UserWithSchema.php
//! Upstream: doctrine/data-fixtures tests/Common/DataFixtures/TestPurgeEntity/ExcludedEntity.php tests/Common/DataFixtures/TestPurgeEntity/IncludedEntity.php

use std::sync::Once;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_doctrine_orm::collection_object::ArrayCollectionObject;
use php2rs_doctrine_orm::mapping::attributes::{
    self as attr, ClassAttributes, JoinColumnProperties, MappingAttribute,
};
use php2rs_doctrine_persistence::php_reflection::{
    ClassInfo, PropertyInfo, Visibility, register_class,
};

use super::uuid::UUID;
use super::{new_object, set};

pub const GROUP: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\Group";
pub const GROUP_WITH_SCHEMA: &str =
    "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\GroupWithSchema";
pub const LINK: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\Link";
pub const QUOTED: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\Quoted";
pub const ROLE: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\Role";
pub const USER: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\User";
pub const USER_WITH_SCHEMA: &str =
    "Doctrine\\Tests\\Common\\DataFixtures\\TestEntity\\UserWithSchema";
pub const EXCLUDED: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestPurgeEntity\\ExcludedEntity";
pub const INCLUDED: &str = "Doctrine\\Tests\\Common\\DataFixtures\\TestPurgeEntity\\IncludedEntity";

/// The classes of the directory `TestEntity`.
pub const TEST_ENTITIES: [&str; 7] = [
    GROUP,
    GROUP_WITH_SCHEMA,
    LINK,
    QUOTED,
    ROLE,
    USER,
    USER_WITH_SCHEMA,
];

const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";

/// A class declaration with its attributes.
struct Entity {
    info: ClassInfo,
    attributes: ClassAttributes,
}

impl Entity {
    /// `#[ORM\Entity] class $name`.
    fn new(name: &str) -> Self {
        Self {
            info: ClassInfo::class(name),
            attributes: ClassAttributes::new(name).class(attr::Entity::default()),
        }
    }

    /// `#[ORM\Table(name: $name, schema: $schema)]`.
    fn table(mut self, name: &str, schema: Option<&str>) -> Self {
        self.attributes = self.attributes.class(attr::Table {
            name: Some(name.to_owned()),
            schema: schema.map(str::to_owned),
            ..attr::Table::default()
        });
        self
    }

    /// `private $type|null $name = null`.
    fn nullable(self, name: &str, ty: &str, attributes: Vec<MappingAttribute>) -> Self {
        let property = PropertyInfo::typed(name, ty, true).default_value(Value::Null);
        self.property(name, property, attributes)
    }

    /// `private $type $name`.
    fn typed(self, name: &str, ty: &str, attributes: Vec<MappingAttribute>) -> Self {
        self.property(
            name,
            PropertyInfo::typed(name, ty, false).no_default(),
            attributes,
        )
    }

    fn property(
        mut self,
        name: &str,
        property: PropertyInfo,
        attributes: Vec<MappingAttribute>,
    ) -> Self {
        self.info = self.info.property(property.visibility(Visibility::Private));
        self.attributes = self.attributes.property(name, attributes);
        self
    }

    fn register(self) {
        attr::register_attributes(self.attributes);
        assert!(register_class(self.info));
    }
}

fn column(length: Option<i64>) -> MappingAttribute {
    attr::Column {
        length,
        ..attr::Column::default()
    }
    .into()
}

fn id() -> MappingAttribute {
    attr::Id::default().into()
}

fn identity() -> MappingAttribute {
    attr::GeneratedValue {
        strategy: "IDENTITY".to_owned(),
    }
    .into()
}

fn join_column(name: &str) -> JoinColumnProperties {
    JoinColumnProperties {
        name: Some(name.to_owned()),
        referenced_column_name: Some("id".to_owned()),
        ..JoinColumnProperties::default()
    }
}

fn join_table(name: &str, schema: Option<&str>) -> MappingAttribute {
    attr::JoinTable {
        name: Some(name.to_owned()),
        schema: schema.map(str::to_owned),
        ..attr::JoinTable::default()
    }
    .into()
}

fn group(entity: Entity) -> Entity {
    entity
        .nullable("id", "int", vec![column(None), id()])
        .nullable("code", "string", vec![column(Some(32)), id()])
}

fn user(entity: Entity, class: &str) -> Entity {
    group(entity)
        .nullable("password", "string", vec![column(Some(32))])
        .nullable("email", "string", vec![column(Some(255))])
        .nullable(
            "role",
            ROLE,
            vec![
                attr::ManyToOne {
                    cascade: Some(vec!["persist".to_owned()]),
                    ..attr::ManyToOne::default()
                }
                .into(),
            ],
        )
        .typed(
            "readers",
            COLLECTION,
            vec![
                attr::ManyToMany {
                    inversed_by: Some("authors".to_owned()),
                    ..attr::ManyToMany::new(class)
                }
                .into(),
                join_table("author_reader", Some("readers")),
                attr::JoinColumn(join_column("author_id")).into(),
                attr::InverseJoinColumn(join_column("reader_id")).into(),
            ],
        )
        .typed(
            "authors",
            COLLECTION,
            vec![
                attr::ManyToMany {
                    mapped_by: Some("readers".to_owned()),
                    ..attr::ManyToMany::new(class)
                }
                .into(),
            ],
        )
}

/// Declares the classes, once.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        group(Entity::new(GROUP)).register();
        group(Entity::new(GROUP_WITH_SCHEMA).table("group", Some("test_schema"))).register();
        Entity::new(LINK)
            .typed(
                "id",
                UUID,
                vec![
                    id(),
                    attr::Column {
                        r#type: Some("uuid".to_owned()),
                        ..attr::Column::default()
                    }
                    .into(),
                ],
            )
            .nullable("url", "string", vec![column(Some(150))])
            .register();
        Entity::new(QUOTED)
            .table("`SELECT`", None)
            .nullable("id", "int", vec![column(None), id(), identity()])
            .nullable(
                "select",
                "string",
                vec![
                    attr::Column {
                        length: Some(50),
                        name: Some("`SELECT`".to_owned()),
                        ..attr::Column::default()
                    }
                    .into(),
                ],
            )
            .nullable(
                "selects",
                COLLECTION,
                vec![
                    attr::ManyToMany::new(QUOTED).into(),
                    join_table("`INSERT`", None),
                    attr::JoinColumn(join_column("`SELECT`")).into(),
                    attr::InverseJoinColumn(join_column("`UPDATE`")).into(),
                ],
            )
            .register();
        Entity::new(ROLE)
            .nullable("id", "int", vec![column(None), id(), identity()])
            .nullable("name", "string", vec![column(Some(50))])
            .register();
        user(Entity::new(USER), USER).register();
        user(
            Entity::new(USER_WITH_SCHEMA).table("user", Some("test_schema")),
            USER_WITH_SCHEMA,
        )
        .register();
        for class in [EXCLUDED, INCLUDED] {
            Entity::new(class)
                .nullable("id", "int", vec![column(None), id()])
                .register();
        }
    });
}

/// `new Role()`.
pub fn role() -> Object {
    new_object(ROLE)
}

/// `new Role()` with `setName($name)`.
pub fn role_named(name: &str) -> Object {
    let role = role();
    set(&role, "name", name);
    role
}

/// `new User()`.
pub fn new_user() -> Object {
    let user = new_object(USER);
    for collection in ["readers", "authors"] {
        set(
            &user,
            collection,
            ArrayCollectionObject::value(PhpArray::new()),
        );
    }
    user
}
