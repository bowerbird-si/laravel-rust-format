<?php

use Illuminate\Support\Number;

return [
    'file_size' => static fn ($number, $precision, $max, $locale) => Number::withLocale($locale, fn () => Number::fileSize($number, $precision, $max)),
    'abbreviate' => static fn ($number, $precision, $max, $locale) => Number::withLocale($locale, fn () => Number::abbreviate($number, $precision, $max)),
    'for_humans' => static fn ($number, $precision, $max, $locale) => Number::withLocale($locale, fn () => Number::forHumans($number, $precision, $max)),
    'spell' => static fn ($number, $after = null, $until = null, $locale = 'en') => Number::spell($number, $locale, $after, $until),
    'spell_ordinal' => Number::spellOrdinal(...),
    'ordinal' => Number::ordinal(...),
    'parse' => Number::parse(...),
    'parse_int' => Number::parseInt(...),
    'parse_float' => Number::parseFloat(...),
    'format' => Number::format(...),
    'percentage' => Number::percentage(...),
    'currency' => static fn ($number, $code, $locale, $precision = null, $default = 'USD') => Number::withLocale(
        $locale,
        static fn () => Number::withCurrency(
            $default,
            static fn () => [Number::defaultLocale(), Number::defaultCurrency(), Number::currency($number, $code, precision: $precision)],
        ),
    ),
];
