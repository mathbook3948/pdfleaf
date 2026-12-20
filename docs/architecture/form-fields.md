# Form fields and annotation text

Decides which text that lives in annotations and interactive form fields joins the text of a page.

## Background

A filled form keeps what its fields hold in widget annotations, and a page's content streams do not draw it. A reader sees that text, so it belongs in the Markdown.

## Decisions

- The appearances of widget, free text, and stamp annotations are drawn after the page's own content, as a viewer shows them.
- A field that has no appearance places its value in its box, so a form filled without appearances still reads.
- Field values are read through the field's `/Parent` chain, so every widget of one field reads the same value.
- A check box or a radio button reads as `☒` when checked and `☐` when not, in front of the text it sits beside.
- A password field, a push button, a hidden annotation, and pop-up notes add no text.
- Text from annotations never makes a heading and does not count toward the body size.
- Annotations are drawn under the same caps as the page's content, so a hostile form costs no more than a hostile page.

## Open

None
