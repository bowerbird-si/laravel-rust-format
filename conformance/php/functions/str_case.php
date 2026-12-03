<?php

use Illuminate\Support\Str;

return [
    'limit' => fn (string $value, int $limit) => Str::limit($value, $limit),
    'limit_with' => fn (string $value, int $limit, string $end) => Str::limit($value, $limit, $end),
    'limit_preserve_words' => fn (string $value, int $limit, string $end = '...') => Str::limit($value, $limit, $end, preserveWords: true),
    'words' => fn (string $value, int $count) => Str::words($value, $count),
    'words_with' => fn (string $value, int $count, string $end) => Str::words($value, $count, $end),
    'title' => Str::title(...),
    'headline' => Str::headline(...),
    'ucfirst' => Str::ucfirst(...),
    'lcfirst' => Str::lcfirst(...),
    'upper' => Str::upper(...),
    'lower' => Str::lower(...),
    'ucsplit' => Str::ucsplit(...),
];
