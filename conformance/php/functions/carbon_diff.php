<?php

use Carbon\CarbonImmutable;

return [
    'diff_for_humans_localized' => static fn (CarbonImmutable $date, ?CarbonImmutable $other, array $options, string $locale): string =>
        $date->locale($locale)->diffForHumans($other, $options),
    'diff_for_humans' => static fn (CarbonImmutable $date, ...$args): string => $date->diffForHumans(...$args),
    'diff_for_humans_join_callback' => static fn (CarbonImmutable $date, CarbonImmutable $other, array $options): string =>
        $date->diffForHumans($other, $options + ['join' => static fn (array $parts): string => '['.implode(' | ', $parts).']']),
];
