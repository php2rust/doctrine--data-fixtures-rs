//! `Loader`: loads data fixture classes.
//!
//! PHP includes the fixture files and makes the classes by name. Here a
//! fixture class is compiled in, and [`register_fixture`] declares it with
//! its file and its constructor. The loader finds the classes in the class
//! table of the persistence port.
//!
//! A PHP subclass overrides `addFixture()` or `createFixture()`: here the
//! methods are the provided methods of [`AbstractLoader`], over the state
//! of [`Loader`].
//!
//! Upstream: doctrine/data-fixtures src/Loader.php

#![expect(
    clippy::disallowed_types,
    reason = "fixtures are PHP objects, shared by the loader and its caller"
)]

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_persistence::php_reflection::{
    self, ClassInfo, class_does_not_exist, class_exists, class_info, is_a, register_class,
};

use crate::exception::circular_reference;
use crate::fixture::{DependentFixtureInterface, FixtureInterface};

/// `FixtureInterface::class`.
pub const FIXTURE_INTERFACE: &str = "Doctrine\\Common\\DataFixtures\\FixtureInterface";
/// `SharedFixtureInterface::class`.
pub const SHARED_FIXTURE_INTERFACE: &str = "Doctrine\\Common\\DataFixtures\\SharedFixtureInterface";
/// `AbstractFixture::class`.
pub const ABSTRACT_FIXTURE: &str = "Doctrine\\Common\\DataFixtures\\AbstractFixture";

/// The file extension of fixture files.
const FILE_EXTENSION: &str = ".php";

/// `new $class()`.
pub type FixtureFactory = Arc<dyn Fn() -> Arc<dyn FixtureInterface> + Send + Sync>;

/// The constructors of the declared fixture classes, by lowercased name.
static FACTORIES: LazyLock<RwLock<HashMap<String, FixtureFactory>>> = LazyLock::new(|| {
    register_class(ClassInfo::interface(FIXTURE_INTERFACE));
    register_class(ClassInfo::interface(SHARED_FIXTURE_INTERFACE).implements(FIXTURE_INTERFACE));
    register_class(
        ClassInfo::class(ABSTRACT_FIXTURE)
            .abstract_class()
            .implements(SHARED_FIXTURE_INTERFACE),
    );
    RwLock::default()
});

/// Declares a fixture class and its constructor.
///
/// `info` holds the file that
/// [`AbstractLoader::load_from_directory`] and
/// [`AbstractLoader::load_from_file`] look for, and the interfaces and the
/// parent class. A class that exists already stays as it is; the result
/// says whether this declared it.
#[expect(
    clippy::disallowed_methods,
    reason = "the lock guards one insertion: PHP has no locks to poison"
)]
pub fn register_fixture(info: ClassInfo, factory: FixtureFactory) -> bool {
    let key = info.name().to_ascii_lowercase();
    let mut factories = FACTORIES.write().unwrap_or_else(PoisonError::into_inner);
    let declared = register_class(info);
    if declared {
        factories.insert(key, factory);
    }
    declared
}

/// Makes a declared fixture with its constructor.
///
/// # Errors
///
/// PHP's `Error` for a class that is not declared, and its
/// `ArgumentCountError` for a declared one without a registered
/// constructor: its constructor has required arguments.
#[expect(
    clippy::disallowed_methods,
    reason = "the lock guards one lookup: PHP has no locks to poison"
)]
pub fn new_fixture(class: &str) -> Result<Arc<dyn FixtureInterface>, Thrown> {
    let factory = FACTORIES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .cloned();
    factory.map(|new| new()).ok_or_else(|| {
        if class_exists(class) {
            Thrown::new(
                "ArgumentCountError",
                format!("Too few arguments to function {class}::__construct(), 0 passed"),
                0,
            )
        } else {
            Thrown::new("Error", format!("Class \"{class}\" not found"), 0)
        }
    })
}

fn invalid_argument(message: String) -> Thrown {
    Thrown::new("InvalidArgumentException", message, 0)
}

/// `Doctrine\Common\DataFixtures\Loader`: the state, and the loader that
/// overrides nothing.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the two properties of the PHP class"
)]
pub struct Loader {
    /// The fixture object instances to execute, in the order they were
    /// added; one for each class.
    fixtures: Vec<Arc<dyn FixtureInterface>>,
    /// Determines if we must order fixtures by number.
    order_fixtures_by_number: bool,
    /// Determines if we must order fixtures by their dependencies.
    order_fixtures_by_dependencies: bool,
}

/// `$a <=> $b` of `orderFixturesByNumber()`.
fn compare_orders(a: &dyn FixtureInterface, b: &dyn FixtureInterface) -> Ordering {
    match (a.as_ordered(), b.as_ordered()) {
        (Some(a), Some(b)) => a.get_order().cmp(&b.get_order()),
        (Some(a), None) if a.get_order() != 0 => Ordering::Greater,
        (None, Some(b)) if b.get_order() != 0 => Ordering::Less,
        _ => Ordering::Equal,
    }
}

impl Loader {
    /// `new Loader()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn find(&self, class_name: &str) -> Option<&Arc<dyn FixtureInterface>> {
        self.fixtures
            .iter()
            .find(|fixture| fixture.class() == class_name)
    }

    /// Orders fixtures by number. The comparison is not a total order when
    /// an order is negative, so this is a stable insertion sort, which
    /// gives a result for any comparison.
    fn order_by_number(&self) -> Vec<Arc<dyn FixtureInterface>> {
        let mut ordered: Vec<Arc<dyn FixtureInterface>> = Vec::with_capacity(self.fixtures.len());
        for fixture in &self.fixtures {
            let place = ordered
                .iter()
                .rposition(|before| compare_orders(&**before, &**fixture).is_le())
                .map_or(0, |index| index + 1);
            ordered.insert(place, Arc::clone(fixture));
        }
        ordered
    }

    /// Orders by dependencies the fixtures that are not ordered by number.
    fn order_by_dependencies(&self) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        // First we determine which classes have dependencies and which don't:
        // `None` is unsequenced
        let mut sequences: Vec<(&Arc<dyn FixtureInterface>, Option<usize>)> = Vec::new();
        for fixture in &self.fixtures {
            if fixture.as_ordered().is_some() {
                continue;
            }

            let Some(dependent) = fixture.as_dependent() else {
                // This class has no dependencies, so we assign 0
                sequences.push((fixture, Some(0)));
                continue;
            };

            let class = fixture.class();
            let dependencies = dependent.get_dependencies();
            self.validate_dependencies(&dependencies)?;

            if dependencies.is_empty() {
                return Err(invalid_argument(format!(
                    "Method \"getDependencies\" in class \"{class}\" must return an array of classes which are dependencies for the fixture, and it must be NOT empty."
                )));
            }

            if dependencies.iter().any(|dependency| dependency == class) {
                return Err(invalid_argument(format!(
                    "Class \"{class}\" can't have itself as a dependency"
                )));
            }

            sequences.push((fixture, None));
        }

        // Now we order fixtures by sequence
        let mut sequence = 1;
        loop {
            let unsequenced: Vec<usize> = (0..sequences.len())
                .filter(|&index| sequences[index].1.is_none())
                .collect();
            if unsequenced.is_empty() {
                break;
            }

            let before = sequence;
            for &index in &unsequenced {
                let dependencies = sequences[index]
                    .0
                    .as_dependent()
                    .map_or_default(DependentFixtureInterface::get_dependencies);
                let is_waiting = sequences.iter().any(|(fixture, sequence)| {
                    sequence.is_none()
                        && dependencies
                            .iter()
                            .any(|dependency| dependency == fixture.class())
                });
                if !is_waiting {
                    sequences[index].1 = Some(sequence);
                    sequence += 1;
                }
            }

            // If there're fixtures unsequenced left and they couldn't be sequenced,
            // it means we have a circular reference
            if sequence == before {
                let classes: Vec<&str> = unsequenced
                    .iter()
                    .map(|&index| sequences[index].0.class())
                    .collect();
                return Err(circular_reference(format!(
                    "Classes \"{}\" have produced a CircularReferenceException. An example of this problem would be the following: Class C has class B as its dependency. Then, class B has class A has its dependency. Finally, class A has class C as its dependency. This case would produce a CircularReferenceException.",
                    classes.join(",")
                )));
            }
        }

        // We order the classes by sequence
        sequences.sort_by_key(|(_, sequence)| *sequence);
        Ok(sequences
            .into_iter()
            .map(|(fixture, _)| Arc::clone(fixture))
            .collect())
    }

    fn validate_dependencies(&self, dependencies: &[String]) -> Result<(), Thrown> {
        dependencies
            .iter()
            .find(|class| self.find(class).is_none())
            .map_or(Ok(()), |class| {
                Err(Thrown::new(
                    "RuntimeException",
                    format!(
                        "Fixture \"{class}\" was declared as a dependency, but it should be added in fixture loader first."
                    ),
                    0,
                ))
            })
    }
}

/// `is_readable($fileName)`.
fn is_readable(file_name: &Path) -> bool {
    file_name.is_dir() || File::open(file_name).is_ok()
}

fn is_fixture_file(file: &Path) -> bool {
    file.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.len() > FILE_EXTENSION.len() && name.ends_with(FILE_EXTENSION))
}

/// The files of a `RecursiveIteratorIterator` over `dir`: it does not
/// follow links to directories.
fn files_in(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files_in(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// `parent::addFixture($fixture)`, for a loader that overrides
/// [`AbstractLoader::add_fixture`].
///
/// # Errors
///
/// Those of [`AbstractLoader::add_fixture`].
pub fn add_fixture<L: AbstractLoader + ?Sized>(
    loader: &mut L,
    fixture: Arc<dyn FixtureInterface>,
) -> Result<(), Thrown> {
    if loader.has_fixture(&*fixture) {
        return Ok(());
    }

    let is_ordered = fixture.as_ordered().is_some();
    let dependencies = fixture
        .as_dependent()
        .map(DependentFixtureInterface::get_dependencies);
    if is_ordered && dependencies.is_some() {
        return Err(invalid_argument(format!(
            "Class \"{}\" can't implement \"OrderedFixtureInterface\" and \"DependentFixtureInterface\" at the same time.",
            fixture.class()
        )));
    }

    let state = loader.loader_mut();
    state.fixtures.push(fixture);

    if is_ordered {
        state.order_fixtures_by_number = true;
    } else if let Some(dependencies) = dependencies {
        state.order_fixtures_by_dependencies = true;
        for class in dependencies {
            if !class_exists(&class) {
                continue;
            }

            // Skip adding dependency if already added, avoids issues instantiating fixtures which may have dependencies
            if loader.loader().find(&class).is_some() {
                continue;
            }

            let dependency = loader.create_fixture(&class)?;
            loader.add_fixture(dependency)?;
        }
    }
    Ok(())
}

/// The methods of `Loader`, which a subclass may override.
pub trait AbstractLoader {
    /// The loader a subclass extends: its fixtures.
    fn loader(&self) -> &Loader;

    /// The loader a subclass extends, to change it.
    fn loader_mut(&mut self) -> &mut Loader;

    /// Finds fixture classes in a given directory and loads them.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when `dir` is not a directory, an
    /// `UnexpectedValueException` when a directory cannot be read, and what
    /// [`Self::add_fixture`] throws.
    fn load_from_directory(
        &mut self,
        dir: &Path,
    ) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        if !dir.is_dir() {
            return Err(invalid_argument(format!(
                "\"{}\" does not exist",
                dir.display()
            )));
        }

        let mut files = Vec::new();
        files_in(dir, &mut files).map_err(|e| {
            Thrown::new(
                "UnexpectedValueException",
                format!(
                    "RecursiveDirectoryIterator::__construct({}): Failed to open directory: {e}",
                    dir.display()
                ),
                0,
            )
        })?;
        self.load_from_files(&files)
    }

    /// Finds fixture classes in a given file and loads them.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the file does not exist or cannot
    /// be read, and what [`Self::add_fixture`] throws.
    fn load_from_file(
        &mut self,
        file_name: &Path,
    ) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        if !is_readable(file_name) {
            return Err(invalid_argument(format!(
                "\"{}\" does not exist or is not readable",
                file_name.display()
            )));
        }

        self.load_from_files(&[file_name.to_owned()])
    }

    /// Whether the loader has a fixture of the class of `fixture`.
    fn has_fixture(&self, fixture: &dyn FixtureInterface) -> bool {
        self.loader().find(fixture.class()).is_some()
    }

    /// Gets a specific fixture instance.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when there is none of that class.
    fn get_fixture(&self, class_name: &str) -> Result<Arc<dyn FixtureInterface>, Thrown> {
        self.loader().find(class_name).cloned().ok_or_else(|| {
            invalid_argument(format!("\"{class_name}\" is not a registered fixture"))
        })
    }

    /// Adds a fixture object instance to the loader, and the fixtures it
    /// depends on.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a fixture that is both ordered and
    /// dependent, and what [`Self::create_fixture`] throws.
    fn add_fixture(&mut self, fixture: Arc<dyn FixtureInterface>) -> Result<(), Thrown> {
        add_fixture(self, fixture)
    }

    /// Returns the data fixtures to execute, in their order.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for a dependency that is not in the loader, an
    /// `InvalidArgumentException` for a dependent fixture without
    /// dependencies or with itself as one, and a
    /// `CircularReferenceException`.
    fn get_fixtures(&self) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        let loader = self.loader();
        if !loader.order_fixtures_by_number && !loader.order_fixtures_by_dependencies {
            return Ok(loader.fixtures.clone());
        }

        let mut ordered = if loader.order_fixtures_by_number {
            loader.order_by_number()
        } else {
            Vec::new()
        };

        if loader.order_fixtures_by_dependencies {
            // order_by_dependencies() handles all fixtures which are not
            // ordered by number
            ordered.retain(|fixture| fixture.as_ordered().is_some());
            ordered.extend(loader.order_by_dependencies()?);
        }
        Ok(ordered)
    }

    /// Checks if a given class is transient and should not be considered a
    /// data fixtures class.
    ///
    /// # Errors
    ///
    /// A `ReflectionException` when the class does not exist.
    fn is_transient(&self, class_name: &str) -> Result<bool, Thrown> {
        let info = class_info(class_name).ok_or_else(|| class_does_not_exist(class_name))?;
        Ok(info.is_abstract() || !is_a(class_name, FIXTURE_INTERFACE))
    }

    /// Creates the fixture object from the class (protected upstream).
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a class that is not declared, and its
    /// `ArgumentCountError` for a declared one without a registered
    /// constructor: its constructor has required arguments.
    fn create_fixture(&self, class: &str) -> Result<Arc<dyn FixtureInterface>, Thrown> {
        new_fixture(class)
    }

    /// `loadFromIterator($iterator)` (private upstream): the fixtures of
    /// the classes declared in `files`.
    #[doc(hidden)]
    fn load_from_files(
        &mut self,
        files: &[PathBuf],
    ) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        let included_files: Vec<PathBuf> = files
            .iter()
            .filter(|file| is_fixture_file(file))
            .filter_map(|file| fs::canonicalize(file).ok())
            .collect();

        LazyLock::force(&FACTORIES);
        let mut declared = php_reflection::declared();
        // Make the declared classes order deterministic
        declared.sort_by(|a, b| a.name().cmp(b.name()));

        let mut fixtures = Vec::new();
        for class in declared {
            let is_included = class
                .file_name()
                .and_then(|file| fs::canonicalize(file).ok())
                .is_some_and(|file| included_files.contains(&file));
            if !is_included || self.is_transient(class.name())? {
                continue;
            }

            let fixture = self.create_fixture(class.name())?;
            fixtures.push(Arc::clone(&fixture));
            self.add_fixture(fixture)?;
        }
        Ok(fixtures)
    }
}

impl AbstractLoader for Loader {
    fn loader(&self) -> &Loader {
        self
    }

    fn loader_mut(&mut self) -> &mut Loader {
        self
    }
}
