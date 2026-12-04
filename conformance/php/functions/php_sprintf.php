<?php

return [
    'sprintf' => 'sprintf',
    'sprintf_bytes' => static fn ($format, ...$args) => bin2hex(sprintf($format, ...$args)),
];
