# Polish after loop 2: editor

Changed after the last rating and not rated again. Checked with tests, axe and new pictures.

1. The renderer leaves the paper's rules out where a slide without its picture lies (`packages/ink/src/render/render-core.ts`): one fill in the same paint, nothing while the pen writes (the live stroke has a layer of its own). When the slide arrives, its picture takes the place of the fill in one paint, so the rules never show in between.
2. The texts say what to connect to what: the other device to the home server, this device under Einstellungen.
3. The question is two sentences long, without "Fenster" and without the sentence that repeated Weiterschreiben.
