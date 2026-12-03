<?php

declare(strict_types=1);

use Composer\InstalledVersions;
use voku\helper\ASCII;

require dirname(__DIR__).'/php/vendor/autoload.php';

if (InstalledVersions::getPrettyVersion('voku/portable-ascii') !== '2.1.1') {
    throw new RuntimeException('This generator targets voku/portable-ascii 2.1.1.');
}

$data = dirname(__DIR__).'/php/vendor/voku/portable-ascii/src/voku/helper/data';
$banks = [];
foreach (glob("$data/x*.php") as $file) {
    $banks[substr(basename($file, '.php'), 1)] = require $file;
}

$languages = [];
foreach ((new ReflectionClass(ASCII::class))->getConstants() as $name => $language) {
    if (str_ends_with($name, '_LANGUAGE_CODE')) {
        $languages[] = $language;
    }
}

$scalars = '';
for ($ord = 0; $ord <= 0x10ffff; $ord++) {
    if ($ord < 0xd800 || $ord > 0xdfff) {
        $scalars .= mb_chr($ord, 'UTF-8');
    }
}

function propertyRanges(string $pattern, string $scalars): array
{
    preg_match_all($pattern, $scalars, $matches);

    return array_map(
        fn (string $run): array => [
            mb_ord(mb_substr($run, 0, 1, 'UTF-8'), 'UTF-8'),
            mb_ord(mb_substr($run, -1, 1, 'UTF-8'), 'UTF-8'),
        ],
        $matches[0],
    );
}

echo json_encode([
    'languages' => $languages,
    'maps' => require "$data/ascii_by_languages.php",
    'extras' => require "$data/ascii_extras_by_languages.php",
    'global' => ASCII::charsArrayWithSingleLanguageValues(false, false),
    'banks' => $banks,
    'pcre' => PCRE_VERSION,
    'letters_and_numbers' => propertyRanges('/[\pL\pN]+/u', $scalars),
    'whitespace' => propertyRanges('/\s+/u', $scalars),
], JSON_THROW_ON_ERROR);
