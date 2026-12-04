<?php

/**
 * The tagged value format shared by the PHP generator and the Rust test runner.
 *
 * Plain JSON values mean what they say: integers are PHP ints, numbers with a fraction or exponent
 * are floats, strings, booleans, null and lists are themselves. Everything JSON cannot say exactly
 * is an object with a "t" (type) key:
 *
 *   {"t": "float", "v": "1.005", "bits": "3ff0147ae147ae14"}   a float, exactly (bits win over v)
 *   {"t": "float", "v": "NAN"} / "INF" / "-INF" / "-0"         special floats in cases
 *   {"t": "int", "v": "9223372036854775807"}                   an int written as a string
 *   {"t": "map", "v": [["key", value], [4, value], ...]}                   a PHP array with keys, in order
 *   {"t": "date", "v": "2026-12-03T14:30:00+01:00[Europe/Amsterdam]"}  a CarbonImmutable
 *   {"t": "error", "class": "ValueError", "message": "..."}    PHP threw
 */

use Carbon\CarbonImmutable;
use Carbon\CarbonInterface;

function tagged_decode(mixed $value): mixed
{
    if (! is_array($value)) {
        return $value;
    }
    if (! array_key_exists('t', $value)) {
        return array_map('tagged_decode', $value);
    }

    return match ($value['t']) {
        'float' => isset($value['bits'])
            ? unpack('E', hex2bin($value['bits']))[1]
            : match ($value['v']) {
                'NAN' => NAN,
                'INF' => INF,
                '-INF' => -INF,
                '-0' => -0.0,
                default => (float) $value['v'],
            },
        'int' => (int) $value['v'],
        'map' => (function (array $pairs): array {
            $out = [];
            foreach ($pairs as [$k, $v]) {
                if (! is_int($k) && ! is_string($k)) {
                    throw new InvalidArgumentException('Tagged map keys must be integers or strings');
                }
                $out[$k] = tagged_decode($v);
            }

            return $out;
        })($value['v']),
        'date' => tagged_decode_date($value['v']),
        default => throw new InvalidArgumentException("Unknown tag {$value['t']}"),
    };
}

/** Parses RFC 9557 ("2026-12-03T14:30:00+01:00[Europe/Amsterdam]") or RFC 3339 / Y-m-d text. */
function tagged_decode_date(string $text): CarbonImmutable
{
    if (preg_match('/^(.*)\[([^\]]+)\]$/', $text, $m)) {
        return (new CarbonImmutable($m[1]))->setTimezone($m[2]);
    }

    return new CarbonImmutable($text);
}

function tagged_encode(mixed $value): mixed
{
    if (is_float($value)) {
        return [
            't' => 'float',
            'v' => is_nan($value) ? 'NAN' : (is_infinite($value) ? ($value > 0 ? 'INF' : '-INF') : var_export($value, true)),
            'bits' => bin2hex(pack('E', $value)),
        ];
    }
    if ($value instanceof CarbonInterface) {
        return ['t' => 'date', 'v' => $value->format('Y-m-d\TH:i:s.uP').'['.$value->getTimezone()->getName().']'];
    }
    if (is_array($value)) {
        if (array_is_list($value)) {
            return array_map('tagged_encode', $value);
        }
        $pairs = [];
        foreach ($value as $k => $v) {
            $pairs[] = [$k, tagged_encode($v)];
        }

        return ['t' => 'map', 'v' => $pairs];
    }
    if (is_object($value)) {
        if (method_exists($value, '__toString')) {
            return (string) $value;
        }
        throw new InvalidArgumentException('Cannot encode '.get_class($value));
    }

    return $value;
}

function tagged_error(Throwable $e): array
{
    return ['t' => 'error', 'class' => get_class($e), 'message' => $e->getMessage()];
}
