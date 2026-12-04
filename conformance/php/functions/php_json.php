<?php

use Illuminate\Support\Js;

return [
    'json_encode_with' => static function ($value, $flags, $depth) {
        if ($value === null && $flags === JSON_PARTIAL_OUTPUT_ON_ERROR) {
            $value = [];
            $value[] = &$value;
        }

        $result = json_encode($value, $flags, $depth);

        if ($result === false) {
            throw new JsonException(json_last_error_msg());
        }

        return $result;
    },
    'js_from' => static fn ($value, $flags, $depth) => Js::from($value, $flags, $depth)->toHtml(),
    'js_from_object' => static function (array $pairs, int $flags, int $depth) {
        $object = new stdClass;
        foreach ($pairs as [$key, $value]) {
            $object->{$key} = $value;
        }

        return Js::from($object, $flags, $depth)->toHtml();
    },
    'json_encode' => static fn ($value, $flags = 0) => json_encode($value, $flags | JSON_THROW_ON_ERROR, 512),
    'json_encode_bytes' => static function (string $hex, int $flags): string {
        $result = json_encode(hex2bin($hex), $flags);
        if ($result === false) {
            throw new JsonException(json_last_error_msg());
        }

        return $result;
    },
    'json_depth' => static function (int $depth) {
        $value = null;
        for ($i = 0; $i < $depth; $i++) {
            $value = [$value];
        }

        return json_encode($value, JSON_THROW_ON_ERROR, 512);
    },
];
