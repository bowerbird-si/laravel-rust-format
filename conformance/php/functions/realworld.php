<?php

use Carbon\CarbonImmutable;
use Illuminate\Support\Number;
use Illuminate\Support\Str;

return [
    'slug' => static fn (string $s): string => Str::slug($s),
    'limit' => static fn (string $s, int $n): string => Str::limit($s, $n),
    'headline' => static fn (string $s): string => Str::headline($s),
    'title' => static fn (string $s): string => Str::title($s),
    'plural' => static fn (string $word, int|float $count): string => Str::plural($word, $count),
    'number_format' => static fn (int|float $n, int $decimals): string => number_format($n, $decimals),
    'file_size' => static fn (int|float $bytes, int $p): string => Number::fileSize($bytes, precision: $p),
    'currency' => static fn (int|float $n, string $code): string|false => Number::currency($n, in: $code),
    'percentage' => static fn (int|float $n, int $p): string => Number::percentage($n, precision: $p),
    'abbreviate' => static fn (int|float $n, int $p): string => Number::abbreviate($n, precision: $p),
    'date_format' => static fn (CarbonImmutable $date, string $format): string => $date->format($format),
    'diff_for_humans' => static fn (CarbonImmutable $date): string => $date->diffForHumans(),
];
