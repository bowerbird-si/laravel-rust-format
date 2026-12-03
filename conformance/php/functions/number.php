<?php

use Illuminate\Support\Number;

return [
    'format' => Number::format(...),
    'file_size' => Number::fileSize(...),
    'percentage' => Number::percentage(...),
    'currency' => static fn ($number, $code = '', $precision = null) => Number::currency(
        $number, $code, precision: $precision,
    ),
    'abbreviate' => Number::abbreviate(...),
    'for_humans' => Number::forHumans(...),
    'ordinal' => Number::ordinal(...),
    'trim' => Number::trim(...),
    'clamp' => Number::clamp(...),
    'pairs' => Number::pairs(...),
];
