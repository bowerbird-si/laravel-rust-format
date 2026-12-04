<?php

// Compare freshly generated normative outputs against HEAD. Fixture metadata is informational.
$root = 'conformance/expected/php8.4-icu72';
exec('git ls-files -- ' . escapeshellarg($root . '/*.json'), $tracked, $gitStatus);
if ($gitStatus !== 0 || $tracked === []) {
    fwrite(STDERR, "Cannot find tracked normative fixtures.\n");
    exit(1);
}
$paths = array_unique(array_merge($tracked, glob($root . '/*.json')));
sort($paths);

function outputs(array $fixture): array
{
    $outputs = [];
    foreach ($fixture['cases'] as $case) {
        if (array_key_exists($case['id'], $outputs)) {
            throw new RuntimeException("Duplicate case ID: {$case['id']}");
        }
        $outputs[$case['id']] = $case['out'];
    }
    return $outputs;
}

$changed = false;
foreach ($paths as $path) {
    if (!in_array($path, $tracked, true) || !is_file($path)) {
        fwrite(STDERR, "Fixture added or removed: $path\n");
        $changed = true;
        continue;
    }
    $committed = shell_exec('git show ' . escapeshellarg("HEAD:$path"));
    $before = json_decode($committed, true, flags: JSON_THROW_ON_ERROR);
    $after = json_decode(file_get_contents($path), true, flags: JSON_THROW_ON_ERROR);
    if ($before['generated_by'] !== $after['generated_by']) {
        printf("%s runtime metadata: %s -> %s\n", $path, json_encode($before['generated_by']),
            json_encode($after['generated_by']));
    }
    $expected = outputs($before);
    $actual = outputs($after);
    foreach (array_keys($expected + $actual) as $id) {
        if (!array_key_exists($id, $expected) || !array_key_exists($id, $actual) || $expected[$id] !== $actual[$id]) {
            fwrite(STDERR, "$path: changed output for $id\n");
            $changed = true;
        }
    }
}
exit($changed ? 1 : 0);
