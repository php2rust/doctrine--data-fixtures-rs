<?php
// Records PHPCRExecutor, PHPCRPurger and the references to PHPCR documents
// for tests/phpcr_executor_test.rs, on Jackalope with SQLite in memory.

declare(strict_types=1);

use Doctrine\Common\DataFixtures\AbstractFixture;
use Doctrine\Common\DataFixtures\Executor\PHPCRExecutor;
use Doctrine\Common\DataFixtures\Purger\PHPCRPurger;
use Doctrine\DBAL\DriverManager;
use Doctrine\ODM\PHPCR\Configuration;
use Doctrine\ODM\PHPCR\Document\Folder;
use Doctrine\ODM\PHPCR\DocumentManager;
use Doctrine\ODM\PHPCR\Mapping\Driver\AttributeDriver;
use Doctrine\ODM\PHPCR\NodeTypeRegistrator;
use Doctrine\Persistence\ObjectManager;
use Jackalope\RepositoryFactoryDoctrineDBAL;
use Jackalope\Transport\DoctrineDBAL\RepositorySchema;
use PHPCR\SimpleCredentials;

error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require '/oracle/vendor/autoload.php';

function folder(string $name): Folder
{
    $folder = new Folder();
    $folder->setId('/' . $name);

    return $folder;
}

final class FolderFixture extends AbstractFixture
{
    public function __construct(private string $name)
    {
    }

    public function load(ObjectManager $manager): void
    {
        $folder = folder($this->name);
        $this->addReference($this->name . '-before', $folder);
        $manager->persist($folder);
        $manager->flush();
        $this->setReference($this->name . '-after', $folder);
    }
}

function thrown(callable $run): array
{
    try {
        $run();
    } catch (Throwable $e) {
        return [$e::class, $e->getMessage()];
    }

    return ['nothing', ''];
}

$connection = DriverManager::getConnection(['driver' => 'pdo_sqlite', 'memory' => true]);
(new RepositorySchema([], $connection))->reset();
$repository = (new RepositoryFactoryDoctrineDBAL())->getRepository(['jackalope.doctrine_dbal_connection' => $connection]);
$session    = $repository->login(new SimpleCredentials('admin', ''), 'default');
(new NodeTypeRegistrator())->registerNodeTypes($session);
$config = new Configuration();
$config->setMetadataDriverImpl(new AttributeDriver([]));
$dm = DocumentManager::create($session, $config);

$nodes = static fn (): array => array_values(array_filter(
    iterator_to_array($session->getRootNode()->getNodeNames(), false),
    static fn (string $name): bool => ! str_starts_with($name, 'jcr:'),
));

$answers = [];
$dm->persist(folder('old'));
$dm->flush();
$dm->clear();
$answers[] = ['nodes', $nodes()];

$purger    = new PHPCRPurger();
$answers[] = ['manager of the purger', $purger->getObjectManager() !== null];
$answers[] = ['purge without a manager', thrown(static fn () => $purger->purge())];
$executor  = new PHPCRExecutor($dm);
$answers[] = ['execute without a purger', thrown(static fn () => $executor->execute([]))];

$executor  = new PHPCRExecutor($dm, $purger);
$answers[] = ['same manager', $purger->getObjectManager() === $dm];
$executor->execute([new FolderFixture('first')]);
$answers[] = ['nodes after the purge', $nodes()];
$executor->execute([new FolderFixture('second')], true);
$answers[] = ['nodes after append', $nodes()];

$references = $executor->getReferenceRepository();
foreach (['first-before', 'first-after', 'second-before', 'second-after'] as $name) {
    $identity  = $references->getIdentitiesByClass()[Folder::class][$name] ?? null;
    $answers[] = [$name, $references->hasIdentity($name, Folder::class), $identity];
    $reference = $references->getReference($name, Folder::class);
    try {
        $id = ['Ok' => $reference->getId()];
    } catch (Throwable $e) {
        $id = ['Err' => $e::class];
    }

    $answers[] = ['reference', $dm->contains($reference), $id];
}

echo json_encode($answers, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
