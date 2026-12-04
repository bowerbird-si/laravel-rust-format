<?php

use Illuminate\Support\Str;

// These dependencies are optional to illuminate/support. Local fixture generation
// may supply the pinned packages from a separate Composer installation.
if ($loader = getenv('STR_PATTERN_ORACLE_AUTOLOAD')) {
    require_once $loader;
}
foreach ([League\CommonMark\GithubFlavoredMarkdownConverter::class, Ramsey\Uuid\Uuid::class, Symfony\Component\Uid\Ulid::class] as $required) {
    if (! class_exists($required)) {
        throw new RuntimeException("str_pattern PHP oracle requires $required. Install the optional Str dependencies or set STR_PATTERN_ORACLE_AUTOLOAD.");
    }
}

$markdown = static function (string $method, string $input, string $html = 'allow', bool $unsafe = true, string $soft = "\n") {
    return Str::$method($input, [
        'html_input' => $html,
        'allow_unsafe_links' => $unsafe,
        'renderer' => ['soft_break' => $soft],
    ]);
};
$pools = [
    'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ',
    '0123456789',
    '~!#$%^&*()-_.,<>?/\\{}[]|:;',
    ' ',
];
$samples = static fn (callable $generator, int $count = 24) => array_map(
    static fn () => $generator(),
    range(1, $count),
);
$uuidProperties = static function (array $ids, string $version) {
    return [
        count(array_unique($ids)) === count($ids),
        count(preg_grep("/^[a-f0-9]{8}-[a-f0-9]{4}-{$version}[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/D", $ids)) === count($ids),
    ];
};
$uuidPrefix = static fn (string $id) => hexdec(substr(str_replace('-', '', $id), 0, 12));
$ulidPrefix = static function (string $id): int {
    $time = 0;
    for ($i = 0; $i < 10; ++$i) {
        $time = $time * 32 + strpos('0123456789ABCDEFGHJKMNPQRSTVWXYZ', $id[$i]);
    }
    return $time;
};
$increasing = static function (array $ids): bool {
    for ($i = 1; $i < count($ids); ++$i) {
        if (strcmp($ids[$i - 1], $ids[$i]) >= 0) {
            return false;
        }
    }
    return true;
};

return [
    'match_first' => fn ($pattern, $subject) => Str::match($pattern, $subject),
    'match_all' => fn ($pattern, $subject) => Str::matchAll($pattern, $subject)->all(),
    'is_match' => fn ($patterns, $subject) => Str::isMatch($patterns, $subject),
    'replace_matches' => fn ($patterns, $replacement, $subject, $limit) => Str::replaceMatches($patterns, $replacement, $subject, $limit),
    'replace_matches_many' => fn ($patterns, $replacements, $subject, $limit) => Str::replaceMatches($patterns, $replacements, $subject, $limit),
    'replace_matches_callback' => fn ($patterns, $subject, $limit) => Str::replaceMatches(
        $patterns,
        fn (array $m) => ($m['word'] ?? '~').'['.$m[0].'|'.($m[1] ?? '~').'|'.($m[2] ?? '~').']',
        $subject,
        $limit,
    ),
    'match_first_limit' => function ($pattern, $subject) {
        $matched = Str::match($pattern, $subject);
        return [preg_match($pattern, $subject) !== false, bin2hex($matched)];
    },
    'markdown' => fn (...$args) => $markdown('markdown', ...$args),
    'inline_markdown' => fn (...$args) => $markdown('inlineMarkdown', ...$args),
    'random_properties' => function ($length = 16) use ($samples) {
        $ids = $samples(fn () => Str::random($length));
        return [
            count(array_filter($ids, fn ($id) => strlen($id) === max($length, 0))) === count($ids),
            count(preg_grep('/^[0-9a-zA-Z]*$/D', $ids)) === count($ids),
        ];
    },
    'password_properties' => function ($length = 32, $letters = true, $numbers = true, $symbols = true, $spaces = false) use ($samples, $pools) {
        $enabled = array_intersect_key($pools, array_filter([$letters, $numbers, $symbols, $spaces]));
        $allowed = implode('', $enabled);
        $ids = $samples(fn () => Str::password($length, $letters, $numbers, $symbols, $spaces));
        $checks = [true, true, true];
        foreach ($ids as $id) {
            $checks[0] = $checks[0] && strlen($id) === max($length, 0);
            $checks[1] = $checks[1] && strspn($id, $allowed) === strlen($id);
            $supported = count(array_filter($enabled, fn ($pool) => strpbrk($id, $pool) !== false));
            $checks[2] = $checks[2] && $supported === min(max($length, 0), count($enabled));
        }
        return $checks;
    },
    'uuid_properties' => fn () => $uuidProperties($samples(fn () => (string) Str::uuid()), '4'),
    'ordered_uuid_properties' => function () use ($samples, $uuidProperties, $uuidPrefix) {
        $ticks = static function (): int {
            $time = gettimeofday();
            return $time['sec'] * 100000 + intdiv($time['usec'], 10);
        };
        $before = $ticks();
        $ids = $samples(fn () => (string) Str::orderedUuid());
        $after = $ticks();
        return [
            ...$uuidProperties($ids, '4'),
            count(array_filter($ids, fn ($id) => $uuidPrefix($id) >= $before && $uuidPrefix($id) <= $after)) === count($ids),
        ];
    },
    'uuid7_properties' => function ($instant) use ($samples, $uuidProperties, $uuidPrefix, $increasing) {
        $time = new DateTimeImmutable($instant);
        $ids = $samples(fn () => (string) Str::uuid7($time));
        return [
            ...$uuidProperties($ids, '7'),
            count(array_filter($ids, fn ($id) => $uuidPrefix($id) === (int) $time->format('Uv'))) === count($ids),
            $increasing($ids),
        ];
    },
    'ulid_properties' => function ($instant) use ($samples, $increasing, $ulidPrefix) {
        $time = new DateTimeImmutable($instant);
        $ids = $samples(fn () => (string) Str::ulid($time));
        return [
            count(array_unique($ids)) === count($ids),
            count(preg_grep('/^[0-7][0-9A-HJKMNP-TV-Z]{25}$/D', $ids)) === count($ids),
            count(array_filter($ids, fn ($id) => $ulidPrefix($id) === (int) $time->format('Uv'))) === count($ids),
            $increasing($ids),
        ];
    },
];
