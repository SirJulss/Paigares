# User research

Results from real students: the interviews in M0, the two usability tests and the classmate who joins by runbook in M7 (plan, "Meilensteine", "Was nur du kannst"). The desk research that the plan was built on is elsewhere, in [`docs/design/research/`](../design/research/).

The owner invites the students and leads the sessions. Guides and tasks are written with `design:user-research`; the results are summarised with `design:research-synthesis`.

## Layout

```
docs/research/
├─ README.md
├─ handwriting/            sheets to copy and solve, for measuring the reader
├─ m0-interviews/          5 interviews with classmates, 20 minutes each
│  ├─ guide.md             the interview guide
│  ├─ notes-p1.md … p5.md  notes per session, anonymised
│  └─ synthesis.md         themes, insights, and what they would change in the scope table
├─ m3-usability-1/         usability test 1 with five students
│  ├─ tasks.md             tasks and success criteria
│  ├─ results.md           per task and person: success, steps, time, SEQ; SUS per person
│  └─ synthesis.md
├─ m7-join/                one real classmate joins by docs/runbooks/invite-classmate.md
│  └─ report.md            each step, where it stuck, the cause the join screen named
└─ m8-usability-2/         usability test 2 with five students, before 10.07.2027
   ├─ tasks.md             includes the two rating buttons of flashcard review
   ├─ results.md
   └─ synthesis.md
```

## What each result has to contain

- **Interviews (M0):** whether the step-count table and the bar contents match how students really work, which lecture content they draw most, how they organise a semester today.
- **Usability tests (M3, M8):** for each core task success, steps, time and SEQ (1 to 7); SUS per person. The 1.0 targets are SUS ≥ 80 and SEQ ≥ 6 of 7 on every core task.
- **Every synthesis** ends with a short list "would change in the plan": a row of the scope table, a step count, a control. The owner decides on each before the next milestone starts, and the decision becomes a line in `docs/plan.md`.

## Privacy

- Participants appear as P1 to P5. No names, student ids, e-mail addresses, photos or recordings in this repository.
- Quotes are short and cannot identify the person.
- Handwriting samples never come here; they belong to the private repository for the golden set.
- Raw recordings, if any, stay with the owner and are deleted after the synthesis.
