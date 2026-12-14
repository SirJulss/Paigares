# copy-check: editor (loop 3), German and English rendered text
12 states at 1280 and 412 in de-DE and en-GB (text.json), plus the shots in shots-en. Text is identical to loop 2 except the error state's hidden h1 ("Vorlesung" / "Lecture", new). No word repeats in neighbouring elements; buttons name actions; no "OK", no middle dots, no em dashes, "du", no exclamation marks.
Findings
1. The failure toast "Das hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher." appears after every pen colour or type pick: it says nothing was lost but not what failed or what to do, and here it is a false alarm (follows from walkthrough defect 1).
2. The error state's stage label reads "Seiten von Vorlesung 0" / "Lecture 0 pages": a made-up number.
