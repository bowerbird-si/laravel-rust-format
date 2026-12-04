<?php

use Illuminate\Support\Str;

return [
    'append' => static fn ($text, ...$parts) => (string) Str::of($text)->append(...$parts),
    'prepend' => static fn ($text, ...$parts) => (string) Str::of($text)->prepend(...$parts),
    'camel' => Str::camel(...),
    'kebab' => Str::kebab(...),
    'snake' => Str::snake(...),
    'studly' => Str::studly(...),
    'pascal' => Str::pascal(...),
    'convert_case' => Str::convertCase(...),
    'deduplicate' => Str::deduplicate(...),
    'mask' => Str::mask(...),
    'numbers' => Str::numbers(...),
    'pad_both' => Str::padBoth(...),
    'pad_left' => Str::padLeft(...),
    'pad_right' => Str::padRight(...),
    'repeat' => Str::repeat(...),
    'replace' => Str::replace(...),
    'replace_array' => Str::replaceArray(...),
    'replace_first' => Str::replaceFirst(...),
    'replace_last' => Str::replaceLast(...),
    'replace_start' => Str::replaceStart(...),
    'replace_end' => Str::replaceEnd(...),
    'remove' => Str::remove(...),
    'reverse' => Str::reverse(...),
    'swap' => Str::swap(...),
    'squish' => Str::squish(...),
    'trim' => fn (...$args) => bin2hex(Str::trim(...$args)),
    'ltrim' => fn (...$args) => bin2hex(Str::ltrim(...$args)),
    'rtrim' => fn (...$args) => bin2hex(Str::rtrim(...$args)),
    'ucwords' => Str::ucwords(...),
    'word_count' => Str::wordCount(...),
    'word_wrap' => Str::wordWrap(...),
    'initials' => Str::initials(...),
    'apa' => Str::apa(...),
    'transliterate' => Str::transliterate(...),
    'transliterate_strict' => fn (string $input, ?string $unknown, ?string $cleaned, ?string $directIcuOutput) =>
        Str::transliterate($input, $unknown, true),
    'to_base64' => Str::toBase64(...),
    'from_base64' => static function (...$args) {
        $decoded = Str::fromBase64(...$args);
        return $decoded === false ? false : bin2hex($decoded);
    },
    'flush_cache' => Str::flushCache(...),
];
