<?php

use Carbon\CarbonImmutable;

return [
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
