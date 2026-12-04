<?php

declare(strict_types=1);

// Export Carbon 3.15.1's MIT-licensed locale data and evaluated callbacks.
// Run with php conformance/tools/carbon_locale_data.php from any directory.

use Carbon\CarbonImmutable;
use Carbon\Translator;
use Composer\InstalledVersions;

require __DIR__.'/../php/vendor/autoload.php';

if (InstalledVersions::getPrettyVersion('nesbot/carbon') !== '3.15.1') {
    throw new RuntimeException('This exporter expects Carbon 3.15.1.');
}

date_default_timezone_set('UTC');
mb_internal_encoding('UTF-8');

const CURATED = 'ar cs da de el en en_GB es fi fr he hi id it ja ko nb nl pl pt pt_BR ru sv th tr uk vi zh_CN';
const UNITS = ['year', 'month', 'week', 'day', 'hour', 'minute', 'second', 'millisecond', 'microsecond'];
const SHORT_UNITS = ['y', 'm', 'w', 'd', 'h', 'min', 's', 'ms', 'µs'];
const DIRECTIONS = ['ago', 'from_now', 'before', 'after'];

function rustString(string $text): string
{
    // JSON and Rust differ in how they escape Unicode control characters.
    $encoded = preg_replace_callback('/(?<!\\\\)\\\\u([0-9a-f]{4})/', fn ($match) => '\\u{'.$match[1].'}',
        json_encode($text, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_LINE_TERMINATORS | JSON_THROW_ON_ERROR));
    return preg_replace_callback('/[\p{Cf}\x{2028}\x{2029}]/u',
        fn ($match) => sprintf('\u{%x}', mb_ord($match[0])), $encoded);
}

function rustList(array $items): string
{
    return '['.implode(', ', $items).']';
}

function rustStrings(array $strings): string
{
    return '&'.rustList(array_map(rustString(...), $strings));
}

function template(string $text, int $count): string
{
    return preg_replace('/(?<![0-9])'.preg_quote((string) $count, '/').'(?![0-9])/', ':number', $text);
}

// Keep a prefix and the shortest repeating tail observed at least three times.
function table(array $values): string
{
    $length = count($values);
    $best = $length;
    $head = $values;
    $tail = [];
    for ($size = 1; $size <= 100 && 3 * $size <= $length; $size++) {
        $start = $length - $size;
        while ($start > 0 && $values[$start - 1] === $values[$start - 1 + $size]) {
            $start--;
        }
        if ($length - $start >= 3 * $size && $start + $size < $best) {
            $best = $start + $size;
            $head = array_slice($values, 0, $start);
            $tail = array_slice($values, $start, $size);
        }
    }

    $patterns = array_values(array_unique(array_merge($head, $tail)));
    $ids = array_flip($patterns);
    $indices = array_map(fn ($value) => (string) $ids[$value], array_merge($head, $tail));

    return 'Table { patterns: '.rustStrings($patterns).', indices: &'.rustList($indices).
        ', cycle: '.count($tail).' }';
}

function changes(array $values): string
{
    $changes = [];
    $last = null;
    foreach ($values as $index => $value) {
        if ($last !== $value) {
            $changes[] = "($index, ".rustString($value).')';
            $last = $value;
        }
    }

    return '&'.rustList($changes);
}

function names(CarbonImmutable $date, string $key, string $method, array $dates, string $context): string
{
    $variants = array_fill(0, 3, []);
    $rule = 'Always';
    if ($date->getTranslationMessage($key) instanceof Closure) {
        if ($key !== 'weekdays' || $date->getTranslationMessage('months.0') !== 'січня') {
            throw new RuntimeException("Unknown contextual name callback in {$date->locale()}");
        }
        $rule = 'Ukrainian';
    } else {
        $base = explode('_', $key)[0];
        $rule = match ($date->getTranslationMessage($base.'_regexp')) {
            null => 'Always',
            '/(DD?o?\.?(\[[^\[\]]*\]|\s)+MMMM?|L{2,4}|l{2,4})/' => 'DayDot',
            '/(D[oD]?(\[[^\[\]]*\]|\s)+MMMM?|L{2,4}|l{2,4})/' => 'Day',
            '/(L{2,4}|D[oD]?(\[[^\[\]]*\]|\s)+MMMM?|MMMM?(\[[^\[\]]*\]|\s)+D[oD]?)/' => 'Lithuanian',
            '/(D[oD]?[\s,]+MMMM?|L{2,4}|l{2,4})/' => 'DayComma',
            '/(D[oD]?[\s,]+MMMM|L{2,4}|l{2,4})/' => 'DayCommaLong',
            '/\[\s*(В|в)\s*((?:прошлую|следующую|эту)\s*)?\]\s*dddd/' => 'Russian',
            '/\[ ?[Ууў] ?(?:мінулую|наступную)? ?\] ?dddd/' => 'Belarusian',
            '/^([^d].*|.*[^d])$/' => 'Georgian',
            default => throw new RuntimeException("Unknown $base regexp in {$date->locale()}"),
        };
    }

    foreach ($dates as $sample) {
        $variants[0][] = $sample->$method();
        $variants[1][] = $sample->$method($context);
        if ($rule === 'Ukrainian') {
            $variants[2][] = $sample->$method('[минулої] dddd');
        }
    }
    if ($variants[0] === $variants[1] && $rule !== 'Ukrainian') {
        $rule = 'Always';
        $variants[1] = [];
    }

    return 'Names { rule: ContextRule::'.$rule.', standalone: '.rustStrings($variants[0]).
        ', contextual: '.rustStrings($variants[1]).', genitive: '.rustStrings($variants[2]).' }';
}

function eraBoundary(int|float|string $date): array
{
    if ($date === INF || $date === -INF) {
        $bound = $date > 0 ? 2147483647 : -2147483648;
        return [$bound, $bound];
    }
    if (is_int($date)) {
        return [$date, $date];
    }
    if (!preg_match('/^([+-]?\d+)-(\d+)-(\d+)$/', $date, $parts)) {
        throw new RuntimeException("Unrecognized era boundary $date");
    }

    return [(int) $parts[1], $parts[1] * 10000 + $parts[2] * 100 + $parts[3]];
}

function eras(Translator $translator): string
{
    for ($catalogue = $translator->getCatalogue(); $catalogue; $catalogue = $catalogue->getFallbackCatalogue()) {
        if (!$catalogue->defines('eras.0.since')) {
            continue;
        }
        $eras = [];
        for ($index = 0; $catalogue->defines("eras.$index.since"); $index++) {
            $get = fn (string $key, mixed $default) => $catalogue->defines("eras.$index.$key")
                ? $translator->getFromCatalogue($catalogue, "eras.$index.$key")
                : $default;
            [$sinceYear, $since] = eraBoundary($get('since', 0));
            [, $until] = eraBoundary($get('until', INF));
            $offset = $get('offset', 1);
            $label = rustList(array_map(rustString(...), [$get('abbr', ''), $get('name', ''), $get('narrow', '')]));
            $eras[] = "Era { since_year: $sinceYear, since: $since, until: $until, offset: $offset, label: $label }";
        }

        return '&'.rustList($eras);
    }

    return '&[]';
}

function exportLocale(string $code, array &$shared): array
{
    $date = CarbonImmutable::parse('2024-01-07T00:00:00Z')->locale($code);
    $translator = $date->getLocalTranslator();
    $formats = $date->getIsoFormats();
    foreach (['l', 'll', 'lll', 'llll'] as $name) {
        $formats[$name] ??= preg_replace_callback('/MMMM|MM|DD|dddd/', fn ($match) => substr($match[0], 1),
            $formats[strtoupper($name)] ?? '');
    }

    $weekdays = array_map(fn ($weekday) => $date->addDays($weekday), range(0, 6));
    $months = array_map(fn ($month) => $date->month($month), range(1, 12));
    $calendar = [];
    foreach ($date->getCalendarFormats() as $key => $rule) {
        if (!$rule instanceof Closure) {
            $calendar[] = 'CalendarFormat { week: CalendarWeek::None, patterns: '.rustStrings([(string) $rule]).' }';
            continue;
        }
        $reflection = new ReflectionFunction($rule);
        $comparesWeeks = $reflection->getNumberOfParameters() === 2;
        $mode = $comparesWeeks
            ? (basename($reflection->getFileName()) === 'ka.php' ? 'Iso' : 'Locale')
            : 'None';
        $patterns = [];
        foreach ($weekdays as $current) {
            $patterns[] = (string) $rule($current, $current);
            if ($comparesWeeks) {
                $patterns[] = (string) $rule($current, $current->addWeeks(2));
            }
        }
        if (count(array_unique($patterns)) === 1) {
            $patterns = [$patterns[0]];
        }
        $calendar[] = 'CalendarFormat { week: CalendarWeek::'.$mode.', patterns: '.rustStrings($patterns).' }';
    }

    $meridiems = [[], []];
    for ($minute = 0; $minute < 1440; $minute++) {
        $time = $date->setTime(intdiv($minute, 60), $minute % 60);
        $meridiems[0][] = $time->meridiem();
        $meridiems[1][] = $time->meridiem(true);
    }

    $ordinals = [];
    $hasAlternativeNumbers = $date->getTranslationMessage('alt_numbers.0') !== null;
    foreach (['D' => 31, 'DDD' => 366, 'M' => 12, 'W' => 53, 'w' => 53, 'y' => 399] as $period => $max) {
        $values = [];
        for ($n = 0; $n <= $max; $n++) {
            $value = $date->translate('ordinal', [':number' => $n, ':period' => $period]);
            if ($value === 'ordinal') {
                $values[] = ':number';
                continue;
            }
            $alternate = $hasAlternativeNumbers ? $date->translateNumber($n) : (string) $n;
            $values[] = $alternate === (string) $n ? template($value, $n)
                : template(str_replace($alternate, ':alt', $value), $n);
        }
        $ordinals[] = intern('ORDINAL', table($values), $shared);
    }

    $relative = relative($date, $shared);
    $numbers = [];
    for ($n = 0; $n < 100; $n++) {
        $key = "alt_numbers.$n";
        $number = $date->translate($key);
        $numbers[] = $number === $key ? '' : $number;
    }
    while ($numbers !== [] && end($numbers) === '') {
        array_pop($numbers);
    }
    $powers = [];
    foreach ([10000, 1000, 100] as $power) {
        $key = "alt_numbers_pow.$power";
        $value = $date->translate($key);
        $powers[] = rustString($value === $key ? '' : $value);
    }

    return [
        'formats' => intern('FORMATS', rustStrings(array_map(fn ($value) => $value ?? '', array_values($formats))), $shared),
        'names' => intern('NAMES', '&'.rustList([
            names($date, 'months', 'getTranslatedMonthName', $months, 'D MMMM'),
            names($date, 'months_short', 'getTranslatedShortMonthName', $months, 'D MMMM'),
            names($date, 'weekdays', 'getTranslatedDayName', $weekdays, '[В] dddd [У] dddd [мінулую] dddd'),
            names($date, 'weekdays_short', 'getTranslatedShortDayName', $weekdays, '[В] dddd [У] dddd [мінулую] dddd'),
            names($date, 'weekdays_min', 'getTranslatedMinDayName', $weekdays, '[В] dddd [У] dddd [мінулую] dddd'),
        ]), $shared),
        'calendar' => intern('CALENDARS', '&'.rustList($calendar), $shared),
        'week' => '['.($date->getTranslationMessage('first_day_of_week') ?? 0).', '.
            ($date->getTranslationMessage('day_of_first_week_of_year') ?? 1).']',
        'meridiem' => intern('MERIDIEMS', '&'.rustList(array_map(changes(...), $meridiems)), $shared),
        'ordinals' => intern('ORDINALS', '&'.rustList($ordinals), $shared),
        'relative' => $relative,
        'alt_numbers' => intern('NUMBERS', rustStrings($numbers), $shared),
        'alt_powers' => rustList($powers),
        'eras' => eras($translator),
    ];
}

function relative(CarbonImmutable $date, array &$shared): string
{
    $units = array_merge(UNITS, SHORT_UNITS, array_map(fn ($unit) => 'a_'.$unit, UNITS));
    $keys = $units;
    foreach (DIRECTIONS as $direction) {
        foreach ($units as $unit) {
            $keys[] = $unit.'_'.$direction;
        }
    }

    $tables = [];
    foreach ($keys as $key) {
        if ($date->getTranslationMessage($key) === null) {
            continue;
        }
        $values = [];
        for ($count = 0; $count <= 310; $count++) {
            try {
                $values[] = template($date->translate($key, [], $count), $count);
            } catch (\Symfony\Component\Translation\Exception\InvalidArgumentException $exception) {
                $values[] = "\u{FFFE}";
            }
        }
        $tables[] = '('.rustString($key).', '.intern('RELATIVE', table($values), $shared).')';
    }

    $join = $date->getTranslationMessage('list.0') ?? $date->getTranslationMessage('list') ?? ' ';
    $last = $date->getTranslationMessage('list.1') ?? $join;
    $directions = [];
    $modes = [];
    foreach (DIRECTIONS as $key) {
        $message = $date->getTranslationMessage($key);
        $directions[] = $message instanceof Closure
            ? 'RelativeDirection::Callback('.rustString(pathinfo((new ReflectionFunction($message))->getFileName(), PATHINFO_FILENAME)).')'
            : 'RelativeDirection::Pattern('.rustString($date->translate($key)).')';
        $modes[] = $date->translate($key.'_mode') === 'last' ? 'true' : 'false';
    }
    $special = array_map(fn ($key) => $date->getTranslationMessage($key) === null ? '' : $date->translate($key),
        ['diff_now', 'diff_yesterday', 'diff_tomorrow', 'diff_before_yesterday', 'diff_after_tomorrow']);
    return intern('RELATIVES', 'RelativeData { units: &'.rustList($tables).', join: '.
        rustList(array_map(rustString(...), [$join, $last])).', directions: '.rustList($directions).
        ', last_only: '.rustList($modes).', special: '.rustList(array_map(rustString(...), $special)).' }', $shared);
}

function intern(string $type, string $value, array &$shared): string
{
    if (!isset($shared[$type][$value])) {
        $shared[$type][$value] = $type.'_'.count($shared[$type] ?? []);
    }

    return $shared[$type][$value];
}

function export(array $codes, string $filename): void
{
    $shared = [];
    $lookup = [];
    $records = [];
    $credits = [];
    foreach ($codes as $code) {
        // Use the effective catalogue for each code (including inherited regions).
        $record = exportLocale($code, $shared);
        $body = 'LocaleData { '.implode(', ', array_map(fn ($key) => "$key: ".$record[$key], array_keys($record))).' }';
        $lookup[$code] = intern('LOCALE', $body, $records);
        $file = __DIR__."/../php/vendor/nesbot/carbon/src/Carbon/Lang/$code.php";
        preg_match('/\/\*\s*\* Authors:(.*?)\*\//s', file_get_contents($file), $author);
        if (isset($author[1])) {
            $credits[$code] = implode(', ', array_filter(array_map(
                fn ($line) => trim(preg_replace('/^\s*\*\s*-?\s*/', '', $line)),
                explode("\n", $author[1]),
            )));
        }
    }

    $types = [
        'FORMATS' => '&[&str; 10]', 'NAMES' => '&[Names; 5]', 'CALENDARS' => '&[CalendarFormat; 6]',
        'MERIDIEMS' => '&[&[(u16, &str)]; 2]', 'ORDINAL' => '&Table', 'ORDINALS' => '&[&Table; 6]',
        'RELATIVE' => '&Table', 'RELATIVES' => '&RelativeData', 'NUMBERS' => '&[&str]', 'LOCALE' => '&LocaleData',
    ];
    $output = "// Generated by conformance/tools/carbon_locale_data.php. Do not edit.\n".
        "// Source: nesbot/carbon 3.15.1, src/Carbon/Lang (MIT), Brian Nesbitt and contributors.\n".
        "// Translation authors credited by Carbon:\n";
    foreach ($credits as $code => $authors) {
        $output .= "// $code: $authors\n";
    }
    $output .= "\nuse super::{CalendarFormat, CalendarWeek, ContextRule, Era, LocaleData, Names, RelativeData, RelativeDirection, Table};\n\n";
    $output .= "#[rustfmt::skip]\npub(super) static LOCALES: &[(&str, &LocaleData)] = &[\n";
    foreach ($lookup as $code => $record) {
        $output .= '    ('.rustString($code).", $record),\n";
    }
    $output .= "];\n\n";
    foreach ($shared + $records as $type => $definitions) {
        foreach ($definitions as $value => $name) {
            $reference = in_array($type, ['ORDINAL', 'RELATIVE', 'RELATIVES', 'LOCALE'], true) ? '&' : '';
            $output .= "#[rustfmt::skip]\nstatic $name: {$types[$type]} = $reference$value;\n";
        }
    }
    $path = __DIR__.'/../../crates/core/src/carbon/locale/'.$filename;
    file_put_contents($path, $output);
    echo count($codes)." locales, ".strlen($output)." bytes: $filename\n";
}

$available = Translator::get('en')->getAvailableLocales();
sort($available, SORT_STRING);
$curated = explode(' ', CURATED);
export($curated, 'data.rs');
export(array_values(array_diff($available, $curated)), 'data_all.rs');
