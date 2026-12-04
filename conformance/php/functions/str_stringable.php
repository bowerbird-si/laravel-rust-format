<?php

use Illuminate\Support\Collection;
use Illuminate\Support\Str;
use Illuminate\Support\Stringable;

$chain = static function (string $subject, array $steps) {
    $value = Str::of($subject);
    foreach ($steps as $args) {
        $method = array_shift($args);
        $value = $value->$method(...$args);
    }

    return match (true) {
        $value instanceof Stringable => $value->toString(),
        $value instanceof Collection => $value->all(),
        default => $value,
    };
};

return [
    'chain' => $chain,
    'markdown_chain' => $chain,
    'callback_chain' => static fn ($value) => Str::of($value)
        ->trim()
        ->when(true, fn ($text) => $text->upper())
        ->when(false, fn ($text) => $text->lower())
        ->unless(false, fn ($text) => $text->append('!'))
        ->pipe(fn ($text) => '['.$text.']'),
    'to_boolean' => static fn ($value) => Str::of($value)->toBoolean(),
    'to_integer' => static fn ($value, $base) => Str::of($value)->toInteger($base),
    'to_float' => static fn ($value) => Str::of($value)->toFloat(),
    'scan' => static fn ($subject, $format) => Str::of($subject)->scan($format)->all(),
    'stringable_split' => static fn ($subject, $pattern, $limit, $flags) => Str::of($subject)->split($pattern, $limit, $flags)->all(),
    'split_chars' => static fn ($subject, $length) => Str::of($subject)->split($length)->all(),
    'explode' => static fn ($subject, $separator, $limit) => Str::of($subject)->explode($separator, $limit)->all(),
    'preg_split' => static function ($pattern, $subject, $limit, $flags) {
        $segments = preg_split($pattern, $subject, $limit, $flags);
        if ($segments === false) {
            return false;
        }

        return array_map(
            static fn ($part) => is_array($part) ? [bin2hex($part[0]), $part[1]] : bin2hex($part),
            $segments,
        );
    },
];
