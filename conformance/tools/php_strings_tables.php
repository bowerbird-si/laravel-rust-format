<?php

/**
 * Emits PHP's public HTML translation tables, alias behavior and UTF-8 width ranges as JSON.
 * Invoked by php_strings_tables.py with candidate aliases on stdin.
 */

$aliases = json_decode(stream_get_contents(STDIN), true, flags: JSON_THROW_ON_ERROR);
$tables = [];
foreach ([ENT_HTML401, ENT_XML1, ENT_XHTML, ENT_HTML5] as $document) {
    $encode = get_html_translation_table(HTML_ENTITIES, ENT_QUOTES | $document, 'UTF-8');
    $decode = [];
    foreach (array_unique([...$aliases, ...array_values($encode)]) as $entity) {
        $value = html_entity_decode($entity, ENT_QUOTES | $document, 'UTF-8');
        if ($value !== $entity && ! str_starts_with($entity, '&#')) {
            $decode[substr($entity, 1, -1)] = $value;
        }
    }
    $tables[] = [$encode, $decode];
}
$ranges = [];
$start = null;
for ($code = 0; $code < 0x110000; ++$code) {
    $wide = ($code < 0xd800 || $code > 0xdfff) && mb_strwidth(mb_chr($code, 'UTF-8'), 'UTF-8') === 2;
    if ($wide) {
        $start ??= $code;
    } elseif ($start !== null) {
        $ranges[] = [$start, $code - 1];
        $start = null;
    }
}
if ($start !== null) {
    $ranges[] = [$start, 0x10ffff];
}
echo json_encode([PHP_VERSION, $tables, $ranges], JSON_THROW_ON_ERROR);
