#!/usr/bin/env bash
# Record test vectors from the pinned upstream source in the PHP oracle.
#
# The recorder loads doctrine/data-fixtures and its dependencies from a
# Composer install of oracle/composer.json, made in upstream/oracle-vendor/
# with the composer:2 image on first use, and the test entities from
# upstream/doctrine/data-fixtures.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1
[[ -d upstream/doctrine/data-fixtures ]] || { echo "Fetch upstream first" >&2; exit 1; }
mount=$root
command -v cygpath > /dev/null && mount=$(cygpath -m "$root")
vendor=upstream/oracle-vendor
if ! cmp -s oracle/composer.json "$vendor/composer.json" || [[ ! -f $vendor/vendor/autoload.php ]]; then
    mkdir -p "$vendor"
    cp oracle/composer.json "$vendor/composer.json"
    docker run --rm -v "$mount/$vendor:/app" -w /app composer:2 \
        update --no-interaction --no-dev --ignore-platform-reqs >&2
fi
mkdir -p oracle/out
tmp=$(mktemp -p oracle/out)
trap 'rm -f "$tmp"' EXIT
for name in data_fixtures phpcr; do
    docker compose -f oracle/compose.yaml run --rm -T -v "$mount/$vendor:/oracle:ro" \
        php "oracle/recorders/$name.php" > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    cp "$tmp" "tests/data/$name.json"
done
