# Optional content

Decides which text of a page is left out because the file hides its layer.

## Background

A PDF can put content in optional content groups, called layers, and a viewer shows only the layers its configuration turns on. Text in a layer that is off when the file opens is not what a reader sees, so it does not belong in the Markdown.

## Decisions

- Only the default configuration `/D` of `/OCProperties` decides, and `/Usage`, `/AS`, and the print and view events are not consulted.
- A group is hidden when the base state is `OFF` and `/ON` does not name it, or when the base state is `ON` or `Unchanged` and `/OFF` names it.
- A group that both `/ON` and `/OFF` name is shown.
- A group whose `/Intent`, `View` when absent or malformed, shares no name with the configuration's `/Intent`, `View` when absent or malformed, has no effect and is shown, and `All` on either side matches every intent.
- A membership dictionary combines the states of its groups with `/P`, which is `AnyOn` when absent.
- A visibility expression `/VE` overrides `/OCGs` and `/P`.
- Whatever cannot be decided counts as shown, so text is never dropped on doubt.
- A missing or malformed entry, an unknown policy or operator, a cycle, an expression deeper than 16 levels, and a membership or expression that names more than 256 entries cannot be decided.
- Marked content `/OC` with a name looked up in the resources' `/Properties`, or with an inline dictionary, hides its text up to the matching `EMC`, counting `BMC`, `BDC`, and `EMC` nesting.
- An `EMC` with no open mark is ignored.
- A hidden glyph is not emitted but moves the text matrix as if it were drawn, so the text after it keeps its place.
- Lines and rectangles painted while a mark is hidden are not collected as rulings.
- A form XObject whose `/OC` is hidden, or that is drawn inside hidden marked content, is not run.
- A mark left open at the end of a form does not hide what follows the form.
- Image XObjects show no text, so their `/OC` is not read.
- An annotation drawn as form-field or annotation text is hidden by its own `/OC` the same way.

## Open

None
