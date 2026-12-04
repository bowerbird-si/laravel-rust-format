<?php

return [
    'echo' => static function ($value) {
        ob_start();
        try {
            echo $value;

            return ob_get_contents();
        } finally {
            ob_end_clean();
        }
    },
    'boolval' => 'boolval',
    'intval' => 'intval',
    'floatval' => 'floatval',
    'strval' => 'strval',
    'loose_eq' => static fn ($a, $b) => $a == $b,
    'loose_eq_self' => static fn ($a) => $a == $a,
    'array_filter' => 'array_filter',
    'array_values' => 'array_values',
    'array_append' => static function ($array, ...$items) {
        foreach ($items as $item) {
            $array[] = $item;
        }

        return $array;
    },
    'filter_append' => static function ($array, $item) {
        $array = array_filter($array);
        $array[] = $item;

        return $array;
    },
];
