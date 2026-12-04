#!/usr/bin/env bash
# Regenerates conformance/expected/<runtime>/<group>.json from PHP.
#
#   conformance/generate.sh [group ...]            every local runtime (php8.4, php8.5 on PATH)
#   RUNTIMES=icu72 conformance/generate.sh [group]  the production runtime, in its pinned image
#
#   RUNTIMES=icu72-in-container conformance/generate.sh [group]
#                                                 run inside the pinned image already
#
# The normative reference runtime is PHP 8.4 with ICU 72 (the
# dunglas/frankenphp Bookworm image below). Local Debian 13 PHP builds link ICU 76.
set -euo pipefail
cd "$(dirname "$0")/php"

PROD_IMAGE="dunglas/frankenphp:1.13.1-php8.4-bookworm@sha256:433c1d21d37e256069cd65fbb475cc0d2f75240e49a20584712bbe155b033814"
RUNTIMES="${RUNTIMES:-local}"

[ -d vendor ] || composer install --no-interaction --quiet

if [ "$RUNTIMES" = "local" ] || [ "$RUNTIMES" = "all" ]; then
  for php in php8.4 php8.5; do
    if command -v "$php" >/dev/null; then "$php" generate.php "$@"; fi
  done
fi

# The kit and GitHub's container job already run inside the pinned image.
if [ "$RUNTIMES" = "icu72-in-container" ]; then
  php -r 'exit(PHP_MAJOR_VERSION === 8 && PHP_MINOR_VERSION === 4 && defined("INTL_ICU_VERSION") && INTL_ICU_VERSION === "72.1" ? 0 : 1);' ||
    { echo "Expected PHP 8.4 with ICU 72.1" >&2; exit 1; }
  php generate.php "$@"
fi

if [ "$RUNTIMES" = "icu72" ] || [ "$RUNTIMES" = "all" ]; then
  docker_cmd=(docker)
  docker info >/dev/null 2>&1 || docker_cmd=(sudo docker)
  "${docker_cmd[@]}" run --rm -v "$(cd .. && pwd)":/conformance -w /conformance/php --user "$(id -u):$(id -g)" \
    --entrypoint sh "$PROD_IMAGE" -c 'php -m | grep -qi intl || { echo "intl missing in image" >&2; exit 1; }; php generate.php "$@"' sh "$@"
fi
