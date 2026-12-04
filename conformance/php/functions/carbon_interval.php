<?php

declare(strict_types=1);

use Carbon\CarbonInterval;

$parts = static function (array $parts): CarbonInterval {
    $interval = new CarbonInterval('PT0S');
    [$interval->y, $interval->m, $interval->d, $interval->h, $interval->i, $interval->s, $micros, $invert] = $parts;
    $interval->f = $micros / 1_000_000;
    $interval->invert = (int) $invert;
    return $interval;
};

$pattern = '%R|%r|%y|%m|%d|%h|%i|%s|%f|%a';
$describe = static fn (CarbonInterval $i): array => [$i->format($pattern), $i->spec(), $i->spec(true, true)];
$withCascade = static fn (CarbonInterval $i): array => [$describe($i), $describe($i->copy()->cascade())];

return [
    'spec' => static fn ($value) => $describe(new CarbonInterval($value)),
    'constructor' => static fn ($unit, $count) => $withCascade(CarbonInterval::$unit($count)),
    'from_string' => static fn ($value) => $describe(CarbonInterval::fromString($value)),
    'parts' => static fn ($value) => $withCascade($parts($value)),
    'format' => static fn ($value, $format) => (new CarbonInterval($value))->format($format),
    'humans' => static fn ($value, $options) => (new CarbonInterval($value))->locale($options['locale'] ?? 'en')->forHumans($options),
    'total' => static fn ($value, $unit) => $parts($value)->total($unit),
    'custom' => static function ($value, $hours, $days) use ($parts, $describe) {
        $saved = CarbonInterval::getCascadeFactors();
        $custom = array_replace($saved, ['dayz' => [$hours, 'hours'], 'weeks' => [$days, 'dayz']]);
        try {
            CarbonInterval::setCascadeFactors($custom);
            $i = $parts($value);
            return [$i->total('hours'), $describe($i->cascade())];
        } finally {
            CarbonInterval::setCascadeFactors($saved);
        }
    },
    'diff' => static function ($start, $end, $absolute) use ($describe) {
        $i = $start->diff($end, $absolute);
        return [$describe($i), $i->total('hours')];
    },
];
