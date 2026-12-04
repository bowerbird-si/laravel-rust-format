<?php

declare(strict_types=1);

use Carbon\CarbonInterval;
use Carbon\CarbonPeriod;

$describe = static function (CarbonPeriod $p, int $flags): array {
    $p->setOptions(
        ($flags & 1 ? CarbonPeriod::EXCLUDE_START_DATE : 0)
        | ($flags & 2 ? CarbonPeriod::EXCLUDE_END_DATE : 0),
    );
    return [$p->spec(), $p->toString(), array_map(static fn ($date) => $date->format('Y-m-d\TH:i:s.uP'), $p->toArray())];
};

$dateFormat = 'Y-m-d H:i:s.u P';
return [
    'shift_timezone' => static fn ($value, $zone) => $value->shiftTimezone($zone)->format($dateFormat),
    'week' => static function ($value, $locale) use ($dateFormat): array {
        $value = $value->locale($locale);
        return [$value->startOfWeek()->format($dateFormat), $value->endOfWeek()->format($dateFormat), $value->week(), $value->isoWeek()];
    },
    'iso' => static fn ($spec, $flags) => $describe(CarbonPeriod::createFromIso($spec), $flags),
    'bounds' => static fn ($start, $end, $spec, $invert, $flags) => $describe(
        CarbonPeriod::create($start, (new CarbonInterval($spec))->invert($invert), $end),
        $flags,
    ),
];
