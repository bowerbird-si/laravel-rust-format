<?php
declare(strict_types=0);

use Carbon\Carbon;
use Carbon\CarbonImmutable;
require __DIR__.'/../php/vendor/autoload.php';
require __DIR__.'/../php/lib/tagged.php';

set_error_handler(fn () => true);
date_default_timezone_set('UTC');
setlocale(LC_ALL, 'C');
ini_set('precision', '14');
ini_set('serialize_precision', '-1');
const OUTPUT_FLAGS = JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES;
if (($argv[1] ?? '') === '--zones') {
    echo implode("\n", DateTimeZone::listIdentifiers(DateTimeZone::ALL_WITH_BC)), "\n";
    exit;
}
if (($argv[1] ?? '') === '--runtime') {
    echo json_encode(['php' => PHP_VERSION, 'icu' => INTL_ICU_VERSION, 'pcre' => PCRE_VERSION]), "\n";
    exit;
}

function encode_raw_bytes(mixed $value): mixed
{
    if (is_string($value) && !mb_check_encoding($value, 'UTF-8')) {
        return ['harness' => 'raw bytes', 'hex' => bin2hex($value)];
    }
    return is_array($value) ? array_map('encode_raw_bytes', $value) : $value;
}

$registries = [];
$lastNow = null;
while (($line = fgets(STDIN)) !== false) {
    $request = json_decode($line, true, 512, JSON_THROW_ON_ERROR);
    $group = $request['group'];
    $fn = $request['fn'];
    $registry = $registries[$group] ??= require __DIR__."/../php/functions/$group.php";
    if (!isset($registry[$fn])) {
        throw new LogicException("$group/$fn");
    }
    $now = $request['now'] ?? null;
    if ($now !== $lastNow) {
        Carbon::setTestNow($now ? new Carbon($now) : null);
        CarbonImmutable::setTestNow($now ? new CarbonImmutable($now) : null);
        $lastNow = $now;
    }
    try {
        $args = array_map('tagged_decode', $request['args']);
        $out = tagged_encode($registry[$fn](...$args));
    } catch (Throwable $e) {
        $out = tagged_error($e);
    }
    if (($request['diagnostic'] ?? '') === 'clock') {
        $date = $args[0];
        $effective = $date->nowWithSameTz()->utc()->format('Y-m-d\TH:i:s.u\Z');
        $out = ['effective' => $effective, 'value' => $out];
    }
    echo json_encode(encode_raw_bytes($out), OUTPUT_FLAGS), "\n";
}
