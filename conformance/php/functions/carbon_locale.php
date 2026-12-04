<?php

use Carbon\CarbonImmutable;
use Carbon\Translator;

$select = static function (CarbonImmutable $date, string $locale): CarbonImmutable {
    $selected = $date->locale($locale);
    return $selected->getTranslationMessage('months.0') === null &&
        !in_array($selected->locale(), Translator::get('en')->getAvailableLocales(), true)
        ? $selected->locale('en')
        : $selected;
};

return [
    'iso_format' => static fn (string $locale, CarbonImmutable $date, string $pattern): string =>
        $select($date, $locale)->isoFormat($pattern),
    'translated_format' => static fn (string $locale, CarbonImmutable $date, string $pattern): string =>
        $select($date, $locale)->translatedFormat($pattern),
    'calendar' => static fn (string $locale, CarbonImmutable $date, CarbonImmutable $reference): string =>
        $select($date, $locale)->calendar($reference),
    'diff_for_humans_in' => static fn (string $locale, CarbonImmutable $date, ?CarbonImmutable $reference): string =>
        $select($date, $locale)->diffForHumans($reference),
];
