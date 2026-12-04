<?php

// Read PHP 8.4 mbstring behavior without copying its implementation.
if (PHP_MAJOR_VERSION !== 8 || PHP_MINOR_VERSION !== 4) {
    throw new RuntimeException('Generate these tables with PHP 8.4.');
}
[$upper, $lower, $title, $fold, $simpleFold, $titleKeep, $titleSet] = array_fill(0, 7, []);
for ($point = 0; $point <= 0x10ffff; $point++) {
    if ($point >= 0xd800 && $point <= 0xdfff) {
        continue;
    }
    $char = mb_chr($point, 'UTF-8');
    foreach ([
        MB_CASE_UPPER_SIMPLE => &$upper,
        MB_CASE_LOWER_SIMPLE => &$lower,
        MB_CASE_TITLE_SIMPLE => &$title,
        MB_CASE_FOLD => &$fold,
        MB_CASE_FOLD_SIMPLE => &$simpleFold,
    ] as $mode => &$table) {
        $converted = mb_convert_case($char, $mode, 'UTF-8');
        if ($char !== $converted) {
            $table[$point] = $converted;
        }
    }
    unset($table);
    if (str_ends_with(mb_convert_case('1'.$char.'B', MB_CASE_TITLE_SIMPLE), 'b')) {
        $titleSet[] = $point;
    } elseif (str_ends_with(mb_convert_case('A'.$char.'B', MB_CASE_TITLE_SIMPLE), 'b')) {
        $titleKeep[] = $point;
    }
}

echo json_encode(compact(
    'upper', 'lower', 'title', 'fold', 'simpleFold', 'titleKeep', 'titleSet'
), JSON_THROW_ON_ERROR);
