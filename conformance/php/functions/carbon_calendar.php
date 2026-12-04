<?php

declare(strict_types=1);

use Carbon\CarbonImmutable;

// DateInterval's ISO parser accepts integral seconds only. Extract the fraction
// separately to feed the same microsecond-precise interval to PHP and Jiff.
$span = static function (string $span): DateInterval {
    $inverted = str_starts_with($span, '-');
    $span = $inverted ? substr($span, 1) : $span;
    $fraction = 0.0;
    $span = preg_replace_callback('/(\d+)\.(\d+)S$/', static function ($match) use (&$fraction) {
        $fraction = (float) ('0.'.str_pad(substr($match[2], 0, 6), 6, '0'));

        return $match[1].'S';
    }, $span);
    $interval = new DateInterval($span);
    $interval->f = $fraction;
    $interval->invert = (int) $inverted;

    return $interval;
};

$functions = [
    'add_span' => static fn ($date, $interval) => $date->add($span($interval)),
    'sub_span' => static fn ($date, $interval) => $date->sub($span($interval)),
    'diff_in_unit' => static fn ($date, $other, $unit, $absolute, $utc) => $date->diffInUnit($unit, $other, $absolute, $utc),
    'start_of_unit' => static fn ($date, $unit) => $date->startOf($unit),
    'end_of_unit' => static fn ($date, $unit) => $date->endOf($unit),
    'start_of_week_on' => static fn ($date, $weekday) => $date->startOfWeek($weekday),
    'end_of_week_on' => static fn ($date, $weekday) => $date->endOfWeek($weekday),
    'is_same_unit' => static fn ($date, $other, $unit) => $date->isSameUnit($unit, $other),
    'is_current_unit' => static fn ($date, $unit) => $date->isCurrentUnit($unit),
    'is_next_unit' => static fn ($date, $unit) => $date->{'isNext'.ucfirst($unit)}(),
    'is_last_unit' => static fn ($date, $unit) => $date->{'isLast'.ucfirst($unit)}(),
    'is_same_month_with_year' => static fn ($date, $other, $sameYear) => $date->isSameMonth($other, $sameYear),
    'is_same_quarter_with_year' => static fn ($date, $other, $sameYear) => $date->isSameQuarter($other, $sameYear),
    'is_start_of_day_with_precision' => static fn ($date, $strict) => $date->isStartOfDay($strict),
    'is_end_of_day_with_precision' => static fn ($date, $strict) => $date->isEndOfDay($strict),
    'is_start_of_day_with_interval' => static fn ($date, $interval) => $date->isStartOfDay(interval: $span($interval)),
    'is_end_of_day_with_interval' => static fn ($date, $interval) => $date->isEndOfDay(interval: $span($interval)),
    'timestamp_ms' => static fn ($date) => $date->getTimestampMs(),
    'timestamp_float' => static fn ($date) => $date->getPreciseTimestamp() / 1_000_000.0,
    'tz_abbreviation' => static fn ($date) => $date->format('T'),
    'local' => static function ($date, $zone) {
        $previous = date_default_timezone_get();
        date_default_timezone_set($zone);
        try {
            return $date->local;
        } finally {
            date_default_timezone_set($previous);
        }
    },
];

$camel = static fn ($name) => lcfirst(str_replace(' ', '', ucwords(str_replace('_', ' ', $name))));
$methods = [
    'add_unit', 'sub_unit', 'set_date', 'set_time', 'set_iso_date', 'set_timezone', 'copy',
    'eq', 'ne', 'gt', 'gte', 'lt', 'lte', 'between', 'between_included', 'between_excluded',
    'min', 'max', 'closest', 'farthest', 'average', 'is_birthday', 'next', 'previous',
];
foreach (['microseconds', 'milliseconds', 'seconds', 'minutes', 'hours', 'days', 'weekdays', 'weeks', 'months', 'quarters', 'years', 'decades', 'centuries', 'millennia'] as $plural) {
    array_push($methods, 'add_'.$plural, 'sub_'.$plural);
    if (! in_array($plural, ['decades', 'centuries', 'millennia'], true)) {
        $methods[] = 'diff_in_'.$plural;
    }
    if (in_array($plural, ['months', 'quarters', 'years', 'decades', 'centuries', 'millennia'], true)) {
        foreach (['add', 'sub'] as $direction) {
            array_push($methods, $direction.'_'.$plural.'_no_overflow', $direction.'_'.$plural.'_with_overflow');
        }
    }
}
$methods[] = 'diff_in_weekend_days';
foreach (['microsecond', 'millisecond', 'second', 'minute', 'hour', 'day', 'week', 'month', 'quarter', 'year', 'decade', 'century', 'millennium'] as $unit) {
    if ($unit !== 'microsecond') {
        array_push($methods, 'start_of_'.$unit, 'end_of_'.$unit);
    }
    array_push($methods, 'is_same_'.$unit, 'is_current_'.$unit, 'is_next_'.$unit, 'is_last_'.$unit);
}
foreach (['month', 'quarter', 'year'] as $unit) {
    array_push($methods, 'first_of_'.$unit, 'last_of_'.$unit, 'nth_of_'.$unit);
}
foreach (['weekday', 'weekend', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday', 'leap_year', 'long_year', 'long_iso_year', 'last_of_month', 'start_of_day', 'end_of_day', 'today', 'yesterday', 'tomorrow', 'past', 'future', 'now_or_future', 'now_or_past'] as $predicate) {
    $methods[] = 'is_'.$predicate;
}
foreach ($methods as $name) {
    $method = $camel($name);
    $functions[$name] = static fn (CarbonImmutable $date, ...$args) => $date->$method(...$args);
}

foreach (['year', 'month', 'day', 'hour', 'minute', 'second', 'micro', 'milli', 'day_of_week', 'day_of_week_iso', 'day_of_year', 'week_of_year', 'iso_week', 'iso_week_year', 'week_of_month', 'week_number_in_month', 'quarter', 'days_in_month', 'days_in_year', 'days_in_quarter', 'timestamp', 'age', 'offset', 'offset_hours', 'dst', 'utc', 'timezone_name', 'decade', 'century', 'millennium'] as $name) {
    $property = $camel($name);
    $functions[$name] = static fn (CarbonImmutable $date) => $date->$property;
}

return $functions;
