<?php

use Illuminate\Support\Str;

return [
    'plural' => Str::plural(...),
    'pluralize' => fn (string $value) => Str::plural($value),
    'singular' => Str::singular(...),
    'plural_studly' => Str::pluralStudly(...),
    'plural_pascal' => Str::pluralPascal(...),
    'plural_prepend' => fn (string $value, $count) => Str::plural($value, $count, true),
];
