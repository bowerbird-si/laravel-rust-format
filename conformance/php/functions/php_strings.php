<?php

// Hex preserves the exact bytes of results PHP can return as invalid UTF-8.
return [
    'nl2br' => 'nl2br',
    'str_pad' => fn (...$args) => bin2hex(str_pad(...$args)),
    'mb_str_pad' => 'mb_str_pad',
    'wordwrap' => fn (...$args) => bin2hex(wordwrap(...$args)),
    'htmlspecialchars' => 'htmlspecialchars',
    'htmlspecialchars_decode' => 'htmlspecialchars_decode',
    'html_entity_decode' => 'html_entity_decode',
    'htmlentities' => 'htmlentities',
    'e' => 'e',
    'strip_tags' => 'strip_tags',
    'trim' => fn (...$args) => bin2hex(trim(...$args)),
    'ltrim' => fn (...$args) => bin2hex(ltrim(...$args)),
    'rtrim' => fn (...$args) => bin2hex(rtrim(...$args)),
    'str_repeat' => 'str_repeat',
    'strrev' => fn ($value) => bin2hex(strrev($value)),
    'substr' => fn (...$args) => bin2hex(substr(...$args)),
    'strlen' => 'strlen',
    'mb_substr' => 'mb_substr',
    'mb_strlen' => 'mb_strlen',
    'mb_strwidth' => 'mb_strwidth',
    'mb_strimwidth' => 'mb_strimwidth',
    'mb_str_split' => 'mb_str_split',
    'str_word_count' => fn ($text, $characters = null) => str_word_count($text, 0, $characters),
    'strtr' => 'strtr',
    'str_replace' => function ($search, $replace, $subject) {
        $result = str_replace($search, $replace, $subject, $count);

        return [$result, $count];
    },
    'str_ireplace' => function ($search, $replace, $subject) {
        $result = str_ireplace($search, $replace, $subject, $count);

        return [$result, $count];
    },
    'addslashes' => 'addslashes',
    'stripslashes' => 'stripslashes',
    'quotemeta' => 'quotemeta',
    'urlencode' => 'urlencode',
    'rawurlencode' => 'rawurlencode',
    'urldecode' => fn ($value) => bin2hex(urldecode($value)),
    'rawurldecode' => fn ($value) => bin2hex(rawurldecode($value)),
    'http_build_query' => 'http_build_query',
    'base64_encode' => 'base64_encode',
    'base64_decode' => function ($value, $strict = false) {
        $decoded = base64_decode($value, $strict);

        return $decoded === false ? false : bin2hex($decoded);
    },
    'bin2hex' => 'bin2hex',
    'crc32' => 'crc32',
    'implode' => 'implode',
    'explode' => 'explode',
];
