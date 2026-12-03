<?php

use Illuminate\Support\Str;

return [
    'ascii' => fn (string $value, string $language = 'en'): string => Str::ascii($value, $language),
    'slug' => function (
        string $title,
        string $separator = '-',
        ?string $language = 'en',
        array $dictionary = [['@', 'at']],
    ): string {
        $map = [];
        foreach ($dictionary as [$from, $to]) {
            $map[$from] = $to;
        }

        return Str::slug($title, $separator, $language, $map);
    },
];
