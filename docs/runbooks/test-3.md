# Test 3: reading on R1

The owner's test of the third test version, planned for 27.12.2026 (plan, "Releases statt großem Wurf"). It takes about one hour, the download of the model not counted. New since Test 1: the app reads your handwriting itself, and nothing else has to be installed for that.

## 1. Before you install

The database has a newer format than in Test 1, and the version of Test 1 does not open it any more. So copy your notes first, with Paigares Next closed:

```sh
cp -a ~/.local/share/io.github.sirjulss.paigares.dev ~/paigares-next-before-test-3
```

You need 1.6 GB on the disk and a little more for your ink. Paigares 0.3 is not touched.

## 2. Install

1. GitHub → **Actions** → **Test builds** → the run named in the request to you → artefact `paigares-next-linux-<commit>`. With the GitHub CLI: `gh run download <run id> --repo SirJulss/paigares --name paigares-next-linux-<commit>`.
2. In the unpacked folder:

   ```sh
   sha256sum --check SHA256SUMS
   cd arch && makepkg -si
   ```

3. Look whether the reader's program runs on this laptop. It must print `version:` with the commit `e73bdeb`:

   ```sh
   '/usr/lib/Paigares Next/llama/llama-server' --version
   ```

Other distributions: `docs/runbooks/test-1.md`, section 1.

## 3. Load the model, once

1. Open a lecture and press **Σ** (Reinschrift) left of **⋮**, or the key V.
2. The panel says "Zum Lesen braucht dieses Gerät ein Modell." Press **Modell laden (1,6 GB)**. At 50 Mbit/s this takes about 4 minutes, at 16 Mbit/s about 13.
3. Go on writing meanwhile. If the connection breaks or you close the app, the loaded part stays, and the same button goes on from there.
4. When it is done, the row disappears, and Einstellungen › Schreiben › **Handschrift lesen** says "Dieses Gerät liest deine Handschrift."

After that, no network is needed for reading.

## 4. What you check

| # | Do | Look for | Pass |
| --- | --- | --- | --- |
| 1 | Write five lines, words and formulas mixed, as in a lecture | A line is read about 1.5 s after you stop, or when you begin the next one. The first line after a start waits longer, because the model has to load | |
| 2 | Keep writing while it reads | The line follows the pen as without the reader. Note a lag, a loud fan or a hot laptop | |
| 3 | Note how long a line takes until its LaTeX stands in the panel | Seconds per line, on battery and on the charger. The agents' container (4 cores, no GPU) takes about 4 s; with only the instructions your processor has it took 5 to 8 s there | |
| 4 | Open the Reinschrift, tap a block | Its strokes light up on the page | |
| 5 | Correct a wrong reading: tap the block, take one of **Andere Lesarten**, or **LaTeX bearbeiten**, then **Übernehmen** | "Lesart korrigiert."; Rückgängig takes it back | |
| 6 | "… Lesarten prüfen" in the panel, **Stimmt so** on a right one | "Lesart bestätigt.", and the next one opens | |
| 7 | Editor: press **+** and choose a PDF, or drop one on the window | The slides come after the last page, with room to write; the toast offers Rückgängig | |
| 8 | **⋮** › **Exportieren…** › Lern-PDF › **PDF exportieren** | A reading that is still unsure appears as your handwriting, everything else is set | |
| 9 | The same with Handschrift-PDF, Bild (PNG) and LaTeX-Projekt | The files open; the ZIP compiles in Overleaf | |
| 10 | Close the app, open it again, write a line | The line is read without anything loaded again | |
| 11 | Einstellungen › Handschrift lesen: **Aus**, write a line, back to **Automatisch** | Nothing is read while it is off; the line is read afterwards | |

### The home server on the same machine

Only Paigares on the server's own computer can connect in this version. You need Docker and the artefact `paigares-server-<commit>` of the same run. In its folder:

```sh
docker load -i paigares-server.tar
docker run -d --name paigares-test --network host \
  -e PAIGARES_SERVER_LISTEN=127.0.0.1:8795 -v paigares-test:/data "$(cat IMAGE)"
docker exec paigares-test paigares user add --name Test
docker exec paigares-test paigares pair
```

The last line shows a code. It is valid for 10 minutes and one device.

| # | Do | Look for | Pass |
| --- | --- | --- | --- |
| 12 | Einstellungen › Heimserver › **Mit Heimserver verbinden**: address `http://127.0.0.1:8795`, the code, **Heimserver prüfen**, **Mit Paigares verbinden** | "Verbunden mit Paigares" | |
| 13 | Write a line, look at Einstellungen › Heimserver | "Verbunden mit Paigares, zuletzt synchronisiert …" | |
| 14 | `docker stop paigares-test`, write, `docker start paigares-test` | Writing goes on; the status says that the server is not reachable, and catches up afterwards | |

### Samples of your handwriting

With these the agents measure how well the reader reads *your* writing. The sheets to copy and solve are `docs/research/handwriting/schriftproben.pdf`. Create a course "Schriftproben", bring the PDF into its first lecture with **+**, write below the tasks, correct what was read wrong in the solved ones, close the app, then:

```sh
paigares-next --samples ~/schriftproben.zip --course Schriftproben
```

The file holds that course: your lines as images and strokes, what was read and what you corrected, without times, pen pressure or titles. Without `--course` it holds only the lines you confirmed or corrected, of all courses. Nothing is sent anywhere; an existing file is never replaced. Give it to the agent in the chat, never to the public repository.

## 5. When nothing is read

Einstellungen › Schreiben › Handschrift lesen says what the reader does. Go by that line:

| The line says | What it means | Do |
| --- | --- | --- |
| "Zum Lesen fehlt noch das Modell (1,6 GB)." | The model is not there or not complete | Section 3 again. The panel names the reason of a failed download |
| "Das Modell startet." | llama-server loads the model | Wait a minute. If it stays, look at the log below |
| "Zum Lesen deiner Handschrift fehlt das Programm llama-server. …" | The package is incomplete | Install it again; the first command below shows whether the program is there |
| "Deine Handschrift wird nicht gelesen: …" | The program is there but keeps failing; the line names the reason | The two commands below |
| "Deine Handschrift wird nicht gelesen.", nothing after it | **Aus** is chosen | Choose **Automatisch** |
| "Dieses Gerät liest deine Handschrift.", but a block says "Diese Handschrift ließ sich nicht lesen." | The reader runs; this line was too hard | Tap the block, **Erneut lesen**, or write its LaTeX yourself |

```sh
'/usr/lib/Paigares Next/llama/llama-server' --version
tail -n 40 ~/.local/share/io.github.sirjulss.paigares.dev/reader/llama-server.log
```

- The first one fails with "No such file": the package is incomplete, install it again. "Illegal instruction" or a missing library: send the message.
- No log file: the program was never started. A log that ends in an error: send its last lines. The log holds no text of your notes.
- If you have set `PAIGARES_LLAMA_SERVER`, the app takes that program before its own. Start once with `env -u PAIGARES_LLAMA_SERVER paigares-next`.

Whatever happens to the reader, your ink is saved, and lines that were not read are read later.

## 6. Going back

- **Only without the reader:** Einstellungen › Handschrift lesen: **Aus**. To free the 1.6 GB, delete `~/.local/share/io.github.sirjulss.paigares.dev/models` with the app closed.
- **To the version before:** `sudo pacman -R paigares-next-bin`, install the older package, and put the copy of section 1 back in place of `~/.local/share/io.github.sirjulss.paigares.dev`. What you wrote since then is only in the newer folder, so keep that one under another name.
- **The test server:** `docker rm -f paigares-test`, then `docker volume rm paigares-test` deletes its copy of your notes. Do this after you disconnected the app: Einstellungen › Heimserver, tap **Dieses Gerät**.
- **Paigares 0.3** runs beside it as before.

## 7. Afterwards

Tell the agent pass or fail per row, the seconds per line of row 3, and the three things that disturbed you most. It opens an issue for every fail.
