<?php

$buffered = static function (callable $call): array {
    ob_start();
    try {
        $length = $call();

        return [bin2hex(ob_get_contents()), $length];
    } finally {
        ob_end_clean();
    }
};

return [
    'sprintf' => 'sprintf',
    'sprintf_bytes' => static fn ($format, ...$args) => bin2hex(sprintf($format, ...$args)),
    'printf' => static fn ($format, ...$args) => $buffered(fn () => printf($format, ...$args)),
    'vprintf' => static fn ($format, $args) => $buffered(fn () => vprintf($format, $args)),
    'fprintf' => static function ($format, ...$args) {
        $stream = fopen('php://temp', 'w+b');
        try {
            $length = fprintf($stream, $format, ...$args);
            rewind($stream);

            return [bin2hex(stream_get_contents($stream)), $length];
        } finally {
            fclose($stream);
        }
    },
];
