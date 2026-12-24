<?php
// Records doctrine/data-fixtures for tests/data_fixtures_vectors.rs:
//
//   loader  random fixtures (plain, ordered, dependent), added to a Loader:
//           the order of getFixtures(), or the exception
//   sorter  random graphs in a TopologicalSorter: the order, or the
//           exception
//   purger  the SQL of an ORMPurger on the test entities, in both modes,
//           with exclusions and with a filter
//   proxy   ProxyReferenceRepository::serialize()

declare(strict_types=1);

use Doctrine\Common\DataFixtures\DependentFixtureInterface;
use Doctrine\Common\DataFixtures\FixtureInterface;
use Doctrine\Common\DataFixtures\Loader;
use Doctrine\Common\DataFixtures\OrderedFixtureInterface;
use Doctrine\Common\DataFixtures\ProxyReferenceRepository;
use Doctrine\Common\DataFixtures\Purger\ORMPurger;
use Doctrine\Common\DataFixtures\Sorter\TopologicalSorter;
use Doctrine\DBAL\DriverManager;
use Doctrine\ORM\EntityManager;
use Doctrine\ORM\Mapping\ClassMetadata;
use Doctrine\ORM\ORMSetup;
use Doctrine\Persistence\ObjectManager;
use Doctrine\Tests\Common\DataFixtures\TestEntity\Role;
use Doctrine\Tests\Common\DataFixtures\TestEntity\User;

error_reporting(E_ALL & ~E_USER_DEPRECATED);
$loader = require '/oracle/vendor/autoload.php';
$tests  = __DIR__ . '/../../upstream/doctrine/data-fixtures/tests/Common/DataFixtures';
$loader->addPsr4('Doctrine\\Tests\\Common\\DataFixtures\\', $tests);

/** @return array{string, mixed, 2?: string} */
function outcome(callable $run): array
{
    try {
        return ['ok', $run()];
    } catch (Throwable $e) {
        return ['throws', $e::class, $e->getMessage()];
    }
}

// Fixture classes: PlainN, OrderedN and DependentN, configured by statics.
abstract class Fixture implements FixtureInterface
{
    /** @var array<class-string, mixed> */
    public static array $config = [];

    public function load(ObjectManager $manager): void
    {
    }
}

for ($i = 0; $i < 9; $i++) {
    eval("class Plain$i extends Fixture {}
        class Ordered$i extends Fixture implements " . OrderedFixtureInterface::class . " {
            public function getOrder(): int { return self::\$config[self::class]; }
        }
        class Dependent$i extends Fixture implements " . DependentFixtureInterface::class . " {
            public function getDependencies(): array { return self::\$config[self::class]; }
        }");
}

mt_srand(20261224);
$cases = ['loader' => [], 'sorter' => [], 'purger' => [], 'proxy' => []];

for ($n = 0; $n < 600; $n++) {
    $count = mt_rand(1, 9);
    $kinds = [['Plain', 'Ordered'], ['Plain', 'Dependent'], ['Plain', 'Ordered', 'Dependent'], ['Dependent']][mt_rand(0, 3)];
    $names = [];
    for ($i = 0; $i < $count; $i++) {
        $names[] = $kinds[mt_rand(0, count($kinds) - 1)] . $i;
    }

    shuffle($names);
    // Mostly graphs without a cycle: a fixture depends on a later one
    $isAcyclic       = mt_rand(0, 3) !== 0;
    Fixture::$config = [];
    foreach ($names as $index => $name) {
        if (str_starts_with($name, 'Ordered')) {
            Fixture::$config[$name] = mt_rand(0, 4) === 0 ? 0 : mt_rand($n % 4 === 0 ? -3 : 1, 6);
        } elseif (str_starts_with($name, 'Dependent')) {
            $from = $isAcyclic ? $index + 1 : 0;
            $dependencies = [];
            for ($d = mt_rand($isAcyclic ? 1 : 0, 3); $d > 0; $d--) {
                if ($from < $count) {
                    $dependencies[] = $names[mt_rand($from, $count - 1)];
                }
            }

            if ($dependencies === [] && $isAcyclic) {
                $dependencies[] = 'Plain8';
            }

            Fixture::$config[$name] = $dependencies;
        }
    }

    // Some fixtures come in only as a dependency of another
    $added     = $n % 3 === 0 ? array_slice($names, 0, mt_rand(1, $count)) : $names;
    $cases['loader'][] = [$added, Fixture::$config, outcome(static function () use ($added): array {
        $loader = new Loader();
        foreach ($added as $name) {
            $loader->addFixture(new $name());
        }

        return array_map(static fn (object $f): string => $f::class, array_values($loader->getFixtures()));
    })];
}

for ($n = 0; $n < 400; $n++) {
    $count        = mt_rand(1, 8);
    $allowCycles  = mt_rand(0, 1) === 1;
    $dependencies = [];
    for ($d = mt_rand(0, 10); $d > 0; $d--) {
        $dependencies[] = [(string) mt_rand(1, $count), (string) mt_rand(1, $count + (mt_rand(0, 15) === 0 ? 1 : 0))];
    }

    $cases['sorter'][] = [$allowCycles, $count, $dependencies, outcome(static function () use ($allowCycles, $count, $dependencies): array {
        $sorter = new TopologicalSorter($allowCycles);
        for ($i = 1; $i <= $count; $i++) {
            $sorter->addNode((string) $i, new ClassMetadata((string) $i));
        }

        foreach ($dependencies as [$from, $to]) {
            $sorter->addDependency($from, $to);
        }

        return array_map(static fn (ClassMetadata $m): string => $m->name, $sorter->sort());
    })];
}

function entityManager(string $directory): EntityManager
{
    $config = ORMSetup::createAttributeMetadataConfig([$directory], true);
    $config->enableNativeLazyObjects(true);

    return new EntityManager(DriverManager::getConnection(['driver' => 'sqlite3', 'memory' => true], $config), $config);
}

if (! Doctrine\DBAL\Types\Type::hasType('uuid')) {
    Doctrine\DBAL\Types\Type::addType('uuid', Doctrine\Tests\Common\DataFixtures\TestTypes\UuidType::class);
}

$statements = new ReflectionMethod(ORMPurger::class, 'getPurgeStatements');
foreach (['TestEntity', 'TestPurgeEntity'] as $set) {
    foreach ([ORMPurger::PURGE_MODE_DELETE, ORMPurger::PURGE_MODE_TRUNCATE] as $mode) {
        foreach ([[[], null], [['ExcludedEntity', 'Role', '"INSERT"'], null], [[], 'e']] as [$excluded, $filter]) {
            $em = entityManager("$tests/$set");
            if ($filter !== null) {
                $em->getConnection()->getConfiguration()->setSchemaAssetsFilter(static fn (string $t): bool => ! str_contains($t, $filter));
            }

            $purger = new ORMPurger($em, $excluded);
            $purger->setPurgeMode($mode);
            $cases['purger'][] = [$set, $mode, $excluded, $filter, outcome(static fn (): array => $statements->invoke($purger))];
        }
    }
}

$repository = new ProxyReferenceRepository(entityManager("$tests/TestEntity"));
$cases['proxy'][] = $repository->serialize();
$repository->setReferenceIdentity('admin', ['id' => 1], User::class);
$repository->setReferenceIdentity('12', ['id' => 2], Role::class);
$repository->setReferenceIdentity('role é', ['id' => 3], Role::class);
$cases['proxy'][] = $repository->serialize();

echo json_encode($cases, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
