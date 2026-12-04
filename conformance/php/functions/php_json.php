<?php

return [
    'json_encode' => static fn ($value, $flags = 0) => json_encode($value, $flags | JSON_THROW_ON_ERROR, 512),
    'json_depth' => static function (int $depth) {
        $value = null;
        for ($i = 0; $i < $depth; $i++) {
            $value = [$value];
        }

        return json_encode($value, JSON_THROW_ON_ERROR, 512);
    },
];
