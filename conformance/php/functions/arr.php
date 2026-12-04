<?php

use Illuminate\Support\Arr;
use Illuminate\Support\Collection;

return [
    'arr_join' => Arr::join(...),
    'collection_join' => static fn ($items, ...$args) => (new Collection($items))->join(...$args),
];
