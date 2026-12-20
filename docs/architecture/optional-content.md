# Optional content

Decides which text of a page is left out because the file hides its layer.

## Background

A PDF can put content in optional content groups, called layers, and a viewer shows only the layers its configuration turns on. Text in a layer that is off when the file opens is not what a reader sees, so it does not belong in the Markdown.

## Decisions

- Only the default configuration `/D` of `/OCProperties` decides what is hidden, and usage, print, and view settings are not read.
- Whatever cannot be decided counts as shown, so text is never dropped on doubt.
- A hidden glyph still moves the text position as if it were drawn, so the text after it keeps its place.
- Rulings painted in a hidden layer are not collected, so a hidden layer cannot make a table.
- Forms and annotations in a hidden layer are not drawn.

## Open

None
