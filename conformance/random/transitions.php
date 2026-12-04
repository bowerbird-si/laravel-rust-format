<?php
$zones = file($argv[1], FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES);
foreach ($zones as $name) {
    $zone = new DateTimeZone($name);
    foreach (array_slice($zone->getTransitions(-2208988800, 2145916800) ?: [], 1) as $tr) {
        echo $name, " ", $tr['ts'], "\n";
    }
}
