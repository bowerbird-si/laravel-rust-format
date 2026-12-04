<?php

use Carbon\CarbonImmutable;

return [
    'parse_date' => static function ($text, $zone) {
        try {
            // PHP accepts the instant and IANA zone separately. Jiff accepts their RFC 9557 spelling.
            $date = preg_match('/^(.*)\\[([^\\]]+)\\]$/D', $text, $parts)
                ? CarbonImmutable::parse($parts[1])->setTimezone($parts[2])
                : CarbonImmutable::parse($text, $zone);

            return $date->format('Y-m-d H:i:s.u P U');
        } catch (Carbon\Exceptions\InvalidFormatException) {
            return false;
        }
    },
    'create_from_format' => static function ($format, $text, $zone) {
        try {
            return CarbonImmutable::createFromFormat($format, $text, $zone)->format('Y-m-d H:i:s.u P U');
        } catch (Carbon\Exceptions\InvalidFormatException $error) {
            return $error->getMessage();
        }
    },
    'create_from_timestamp' => static fn ($number, $zone) => CarbonImmutable::createFromTimestamp($number, $zone)->format('Y-m-d H:i:s.u P U'),
    'to_date_time_string_with' => static function (CarbonImmutable $date, $precision) {
        try {
            return $date->toDateTimeString($precision);
        } catch (Carbon\Exceptions\UnitException $error) {
            return $error->getMessage();
        }
    },
    'to_iso_string_keep_offset' => static fn (CarbonImmutable $date) => $date->toISOString(true),
    'format' => fn (CarbonImmutable $date, string $pattern) => $date->format($pattern),
    'to_iso8601_string' => fn (CarbonImmutable $date) => $date->toIso8601String(),
    'to_iso_string' => fn (CarbonImmutable $date) => $date->toISOString(),
    'to_date_string' => fn (CarbonImmutable $date) => $date->toDateString(),
    'to_time_string' => fn (CarbonImmutable $date) => $date->toTimeString(),
    'to_date_time_string' => fn (CarbonImmutable $date) => $date->toDateTimeString(),
    'to_atom_string' => fn (CarbonImmutable $date) => $date->toAtomString(),
    'to_rfc2822_string' => fn (CarbonImmutable $date) => $date->toRfc2822String(),
    'to_formatted_date_string' => fn (CarbonImmutable $date) => $date->toFormattedDateString(),
    'to_day_date_time_string' => fn (CarbonImmutable $date) => $date->toDayDateTimeString(),
    'to_cookie_string' => fn (CarbonImmutable $date) => $date->toCookieString(),
    'to_rss_string' => fn (CarbonImmutable $date) => $date->toRssString(),
    'to_w3c_string' => fn (CarbonImmutable $date) => $date->toW3cString(),
];
