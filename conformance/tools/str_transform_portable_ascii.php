<?php

use Composer\InstalledVersions;
use voku\helper\ASCII;

require __DIR__.'/../php/vendor/autoload.php';

if (InstalledVersions::getPrettyVersion('voku/portable-ascii') !== '2.1.1') {
    throw new RuntimeException('This generator targets voku/portable-ascii 2.1.1.');
}

$reflection = new ReflectionClass(ASCII::class);
$banks = [];
foreach (glob(dirname($reflection->getFileName()).'/data/x*.php') as $file) {
    $banks[hexdec(substr(basename($file), 1, -4))] = require $file;
}

$whitespace = $msword = [];
for ($point = 0; $point <= 0x10ffff; $point++) {
    if ($point >= 0xd800 && $point <= 0xdfff) {
        continue;
    }
    $char = mb_chr($point, 'UTF-8');
    $normalized = ASCII::normalize_whitespace($char);
    if ($normalized === ' ' && $char !== ' ') {
        $whitespace[$point] = $normalized;
    }
    $normalized = ASCII::normalize_msword($char);
    if ($normalized !== $char) {
        $msword[$point] = $normalized;
    }
}

$bidi = array_fill_keys(array_keys($reflection->getStaticPropertyValue('BIDI_UNI_CODE_CONTROLS_TABLE')), '');
echo json_encode(compact('banks', 'whitespace', 'msword', 'bidi'), JSON_THROW_ON_ERROR);
