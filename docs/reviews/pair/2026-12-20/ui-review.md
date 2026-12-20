# UI review of Koppeln, by the builder (20 December 2026)

Not an independent review: the session that built the screen looked at the rendered shots (412x915, 800x1280 and 1280x800, light and dark) before the raters run. It is kept so the raters' findings can be told apart from what was already seen.

## Fixed before the round

| Where | What was wrong | Change |
| --- | --- | --- |
| Gerät koppeln, 412x915 | The bottom sheet filled the whole screen; the code sat at the top, far from the thumb, above a large empty area | The sheet is as tall as its content and sits on the bottom edge |
| Verbinden, home server unreachable | Two buttons that did the same: Erneut versuchen inside the message and Heimserver prüfen below it | The message has no button; the page's one button says Erneut versuchen |
| Section Heimserver, device list | The rows were indented by the browser's list padding, so the hairlines started inside the frame | The list has no padding; rows span the frame |
| Verbinden, code field | The typed code was shown in capitals by `text-transform`, which the behave audit counts as an all-caps label | Removed; the field shows what was typed, the home server compares without case |

## Seen and left (for the raters to weigh)

- **Cosmetic:** on phones each device row is three lines tall because Trennen takes its own line (as the spec asks, like the Papierkorb rows). With three devices the list fills half the screen.
- **Cosmetic:** the slide-over Gerät koppeln is full height from medium up and mostly empty below its two buttons.
- **Cosmetic:** on a 915 px tall phone the form's button sits at about two thirds of the height, not on the bottom edge; it is sticky at the foot only once the form is taller than the screen.
- **Not cosmetic, by design of Test 2:** the address hint and the example are a loopback address. On a second physical device nothing can connect until the home server has TLS (plan, "Loopback ohne TLS").
