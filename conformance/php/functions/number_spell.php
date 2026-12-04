<?php

use Illuminate\Support\Number;

return [
    'spell' => static fn ($number, $after, $until, $locale) => Number::spell($number, $locale, $after, $until),
    'spell_ordinal' => Number::spellOrdinal(...),
    'ordinal' => Number::ordinal(...),
];
