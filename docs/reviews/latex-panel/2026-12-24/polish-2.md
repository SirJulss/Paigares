# Polish after loop 2: Reinschrift

Changed after the last rating and not rated again. Checked with tests, axe and new pictures.

1. The notice is one sentence with Einstellungen öffnen when the program is missing, and two short ones with Erneut versuchen when it fails. PATH, the names and the exit code stand only in Einstellungen. The notice for the missing program is 105 px high at 412 px (108 before, without a button) and 72 px at 800 px and R1 (87 before). At 1280 px both notices grew, to 97 and 118 px (87 before), because the button stands under the text there and no longer squeezes it.
2. The border of a button on the warning fill has the warning colour. The theme gate already holds that pair to 3:1 in every theme; a browser test measures the button itself in all 19.
3. The sign stands on the first line of the text with and without a button beside it; the button starts where the text starts (412 and 1280 px) or stands beside it (800 px and R1).
