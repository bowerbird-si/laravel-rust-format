<?php

/** PhpNumber: how PHP reads numeric strings (is_numeric, then + 0). */
return [
    'numeric' => fn (string $s) => is_numeric($s) ? $s * 1 : null,
];
