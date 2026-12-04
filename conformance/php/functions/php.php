<?php

return [
    'number_format' => 'number_format',
    'round' => 'round',
    'round_with' => static function ($value, $precision, $mode) {
        if (is_string($mode)) {
            $mode = constant("RoundingMode::$mode");
        }

        return round($value, $precision, $mode);
    },
    'echo' => fn ($n) => (string) $n,
    'ucfirst' => 'ucfirst',
    'lcfirst' => 'lcfirst',
    'ucwords' => 'ucwords',
    'strtolower' => 'strtolower',
    'strtoupper' => 'strtoupper',
];
