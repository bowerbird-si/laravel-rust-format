<?php

use Carbon\CarbonImmutable;

$inspect = static fn (DateTimeInterface $date) => $date->format('Y-m-d H:i:s.u P U');

return [
    'strtotime' => static function ($text, $zone) {
        $old = date_default_timezone_get();
        try {
            date_default_timezone_set($zone);

            return strtotime($text, CarbonImmutable::getTestNow()->getTimestamp());
        } finally {
            date_default_timezone_set($old);
        }
    },
    'date_create' => static function ($text, $zone) use ($inspect) {
        $tz = new DateTimeZone($zone);
        $now = CarbonImmutable::getTestNow();
        if ($text === '') {
            return $inspect($now->setTimezone($tz));
        }

        $parts = date_parse($text);
        if ($parts['error_count']) {
            return false;
        }
        // Full dates need no clock, including ISO week/ordinal dates and @timestamps.
        if ($parts['year'] !== false && $parts['month'] !== false && $parts['day'] !== false) {
            $date = date_create($text, $tz);
            return $date ? $inspect($date) : false;
        }

        // strtotime inherits wall fields in the default zone. The constructor inherits them
        // in the effective zone, so run strtotime with the zone the constructor would choose.
        // Abbreviations are fixed offsets, with PHP's DST bit included in the observed offset.
        $effective = match ($parts['zone_type'] ?? 0) {
            3 => $parts['tz_id'],
            default => $zone,
        };
        $offset = ($parts['zone'] ?? 0) + (($parts['is_dst'] ?? false) ? 3600 : 0);
        $fixed = in_array($parts['zone_type'] ?? 0, [1, 2], true);
        $base = $now->getTimestamp();
        if ($fixed) {
            // date_default_timezone_set only accepts zone IDs. Encode the wall fields as UTC
            // and let the expression's own offset affect the timestamp exactly once.
            $base += $offset;
            $effective = 'UTC';
            $tz = new DateTimeZone(sprintf('%s%02d:%02d:%02d', $offset < 0 ? '-' : '+',
                intdiv(abs($offset), 3600), intdiv(abs($offset) % 3600, 60), abs($offset) % 60));
        } else {
            $tz = new DateTimeZone($effective);
        }

        $old = date_default_timezone_get();
        try {
            date_default_timezone_set($effective);
            $seconds = strtotime($text, $base);
        } finally {
            date_default_timezone_set($old);
        }
        if ($seconds === false) {
            return false;
        }

        // modify ignores an embedded zone, and preserves a time if only a date was supplied.
        // Use it on the already localized clock for the fraction only. Drop the base fraction
        // where the constructor sets a date or time, and account for a subsecond carry.
        $whole = $now->setTimezone($tz)->setMicrosecond(0);
        $zero = (int) $whole->modify($text)->format('u');
        $micros = $parts['year'] !== false || $parts['month'] !== false || $parts['hour'] !== false
            ? 0
            : (int) $now->format('u');
        $sum = $zero + $micros;
        $date = (new DateTimeImmutable('@'.($seconds + intdiv($sum, 1000000))))->setTimezone($tz);

        return $inspect($date->setMicrosecond($sum % 1000000));
    },
    'carbon_parse' => static function ($text, $zone) use ($inspect) {
        try {
            return $inspect(CarbonImmutable::parse($text, $zone));
        } catch (Carbon\Exceptions\InvalidFormatException) {
            return false;
        }
    },
    'carbon_modify' => static function ($text, $zone) use ($inspect) {
        try {
            return $inspect(CarbonImmutable::getTestNow()->setTimezone($zone)->modify($text));
        } catch (DateMalformedStringException) {
            return false;
        }
    },
];
