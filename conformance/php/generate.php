<?php

/**
 * Generates conformance/expected/<runtime>/<group>.json from conformance/cases/<group>.json.
 *
 * Usage: php conformance/php/generate.php [group ...]
 *
 * <runtime> is "php<major>.<minor>-icu<major>", for example "php8.4-icu72". Each group's PHP
 * functions live in conformance/php/functions/<group>.php, which returns an array of
 * name => callable. Run "composer install" in conformance/php first.
 */

declare(strict_types=0);

use Carbon\Carbon;
use Carbon\CarbonImmutable;
use Composer\InstalledVersions;

require __DIR__.'/vendor/autoload.php';
require __DIR__.'/lib/tagged.php';

error_reporting(E_ALL);
set_error_handler(fn () => true); // warnings are not part of the output
date_default_timezone_set('UTC');
ini_set('precision', '14');
ini_set('serialize_precision', '-1');

$root = dirname(__DIR__);
$icuMajor = defined('INTL_ICU_VERSION') ? explode('.', INTL_ICU_VERSION)[0] : 'none';
$runtime = sprintf('php%d.%d-icu%s', PHP_MAJOR_VERSION, PHP_MINOR_VERSION, $icuMajor);
$only = array_slice($argv, 1);

$header = [
    'runtime' => $runtime,
    'php' => PHP_VERSION,
    'icu' => defined('INTL_ICU_VERSION') ? INTL_ICU_VERSION : null,
    'icu_data' => defined('INTL_ICU_DATA_VERSION') ? INTL_ICU_DATA_VERSION : null,
    'tzdata' => timezone_version_get(),
    'packages' => array_map(
        fn ($p) => InstalledVersions::getPrettyVersion($p),
        array_combine($p = ['illuminate/support', 'nesbot/carbon', 'doctrine/inflector', 'voku/portable-ascii'], $p),
    ),
];
$header['unicode'] = class_exists(IntlChar::class) ? implode('.', array_slice(IntlChar::getUnicodeVersion(), 0, 3)) : null;

@mkdir("$root/expected/$runtime", 0755, true);

foreach (glob("$root/cases/*.json") as $file) {
    $group = basename($file, '.json');
    if ($only && ! in_array($group, $only, true)) {
        continue;
    }
    $functions = require __DIR__."/functions/$group.php";
    $spec = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
    $results = [];
    $seen = [];

    foreach ($spec['cases'] as $case) {
        $id = $case['id'];
        if (isset($seen[$id])) {
            fwrite(STDERR, "$group: duplicate case id $id\n");
            exit(1);
        }
        $seen[$id] = true;

        $now = $case['now'] ?? $spec['now'] ?? null;
        Carbon::setTestNow($now ? new Carbon($now) : null);
        CarbonImmutable::setTestNow($now ? new CarbonImmutable($now) : null);

        $fn = $case['fn'];
        if (! isset($functions[$fn])) {
            fwrite(STDERR, "$group: no PHP function registered for '$fn'\n");
            exit(1);
        }

        $args = array_map('tagged_decode', $case['args'] ?? []);
        try {
            $out = tagged_encode($functions[$fn](...$args));
        } catch (Throwable $e) {
            $out = tagged_error($e);
        }

        $results[] = array_filter([
            'id' => $id,
            'fn' => $fn,
            'args' => $case['args'] ?? [],
            'now' => $now,
            'out' => $out,
        ], fn ($v, $k) => $k === 'out' || $v !== null, ARRAY_FILTER_USE_BOTH);
    }

    $json = json_encode(
        ['generated_by' => $header, 'group' => $group, 'cases' => $results],
        JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR,
    );
    file_put_contents("$root/expected/$runtime/$group.json", $json."\n");
    fwrite(STDERR, sprintf("%-14s %-18s %4d cases\n", $runtime, $group, count($results)));
}
