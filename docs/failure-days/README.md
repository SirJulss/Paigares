# Failure-injection days

Once a month, in the first week, agents and the lab break Paigares on purpose and check that it fails safely (plan, "Qualität", "Fehlersuche"; process §4). The expected result is the same every time: no data loss, a visible state that says what is safe, and recovery without help.

Each day writes one report: `docs/failure-days/<YYYY-MM>.md`.

## What gets injected

| Area | Faults |
| --- | --- |
| Process and disk | `kill -9` while saving, syncing and migrating; a full disk; a corrupted SQLite page; a truncated file |
| Network and time | Partitions; 10 % packet loss; clock jumps (faketime); a server restart during WebSocket traffic |
| Models and export | A corrupt model file; a TeX or Typst timeout |
| Android | `am kill`; `chrome://crash`; airplane mode during a photo upload |

The plan's minimum is: kill while saving, a full disk, a broken SQLite page, packet loss, clock jumps, a broken model and `chrome://crash`. Add new faults when a bug shows a gap.

## The same day

- A dependency and licence audit with `engineering:tech-debt` (`cargo deny check`, the npm licence script, `cargo xtask licenses` from M1).
- A look at the mutation-testing report (`model`, `core` and `sync` must stay ≥ 80 %).

## Report template

```markdown
# Failure-injection day <YYYY-MM>

Commit: <sha>. Devices and lab hosts: <R1, R7, emulator API ...>.

| Fault | Where | Data lost? | What the user saw | Recovered? | Issue |
| --- | --- | --- | --- | --- | --- |
| kill -9 while saving | R1, app | no | nothing | yes, on restart | |

## New bugs
- <issue link>, P0 to P3, with the failing test that reproduces it

## Licence and debt audit
- <findings, or "nothing new">

## Mutation report
- model <n> %, core <n> %, sync <n> %
```

## Rules

- Every bug found gets an issue with a severity: P0 is data loss or a crash on the pen path and stops all other work; P1 a crash elsewhere, a lost renderer, a wrong merge or a security bug, fixed within the week; P2 a functional bug, fixed within the milestone; P3 cosmetic.
- Every fix brings a test that fails before the fix. Minimised crash inputs join the fuzz corpus.
- Reports contain no note content.
