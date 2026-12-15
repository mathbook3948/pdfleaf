# Form fields and annotation text

Decides which text that lives in annotations and interactive form fields joins the text of a page.

## Background

A filled form keeps what its fields hold in widget annotations, and a page's content streams do not draw it. A reader sees that text, so it belongs in the Markdown.

## Decisions

- `text` draws, after the content streams of a page, the normal appearance `/AP /N` of each annotation in `/Annots` whose subtype is Widget, FreeText, or Stamp, so its glyphs join the page's layout like any other text, and no other subtype is drawn.
- An appearance dictionary of states is read through the annotation's `/AS`, and one with no `/AS` or no such state draws nothing.
- An appearance is placed as the algorithm of PDF 2.0 clause 12.5.5 says: its `/BBox`, transformed by its `/Matrix`, is mapped onto the annotation's `/Rect`, and a missing or empty `/BBox` or an empty `/Rect` draws nothing.
- An annotation with the Hidden or NoView flag, or in optional content that is hidden, is not drawn, and the Invisible, Print, and NoZoom flags are not consulted.
- The appearance runs as a form XObject, so the cycle check, the depth limit, and the form-call cap apply to it, and the annotations of a page have a content-byte allowance of their own, apart from the page's.
- A limit that drawing annotations exceeds, such as the form-call cap, the content-byte allowance of annotations, or the decoding budget, ends the drawing of annotations and never refuses the page, which keeps its content.
- A page draws at most 4096 annotations and looks at no more than 16384 entries of `/Annots`.
- `/FT`, `/Ff`, `/V`, `/DA`, and `/Q` of a widget are read through `/Parent`, and each field node is read once per page and its values are shared by every widget below it.
- A key a node holds, even with a value that cannot be used, such as a name for `/V`, is that node's answer and is never inherited, and a null value counts as no key.
- The values of a field node come from the root of its `/Parent` chain down, so they are the same whichever widget reaches the node first.
- A node with 32 or more ancestors is treated as a root and reads only its own keys.
- A loop in `/Parent` is cut at its node with the smallest object number, which is then the root, so every node of the loop and every node that leads into it reads the same values from any entry.
- Glyphs drawn from annotations never make a heading and do not count toward the body size.
- A text or choice field whose appearance draws no glyph, or that has none, places its `/V` in the widget's `/Rect` as text, in the font and size its `/DA`, or the AcroForm's `/DA`, names from the AcroForm's `/DR`.
- A `/DA` size of 0 is 12 points for a field of several lines and the box height less its padding, from 4 to 12 points, for one line.
- A value is encoded to the font's codes from its Latin-1 range, so characters beyond it are left out, and a value with no font to draw it in is left out.
- A value follows `/Q` for its alignment and the widget's `/MK /R` for its quarter turn, and a field of several lines wraps its words to the width of the box and breaks at the line breaks of the value.
- When the AcroForm's `/NeedAppearances` is true, a text field whose `/V` is wholly within Latin-1 places its value as a field with no appearance does, and draws its appearance only when the value cannot be placed.
- A choice field draws its appearance even then, and places its `/V`, which may be an export value that `/Opt` shows under another text, only when that appearance draws no glyph.
- A password field draws nothing.
- A check box or a radio button has the mark `☒` when its `/AS` names a state other than `Off`, and `☐` otherwise.
- A check box or a radio button with no `/AS` is checked when its `/V` names a state other than `Off` that its normal appearance holds, or names any state other than `Off` when it has no dictionary of states.
- A check box or a radio button still draws its appearance, and its mark, which fills the widget's `/Rect`, is kept apart from the glyphs of the page together with the runs that appearance drew.
- The layout seats each mark after it has left out glyphs drawn twice, in the frame where the mark's direction reads left to right, beside the nearest inked glyph of that direction whose baseline lies within the height of the mark's box and whose box holds the middle of the mark's box, on either side, leaving out the glyphs the box's appearance drew.
- A seated mark goes right before that glyph when it lies to the right and right after it when it lies to the left, with a space between them, and takes its annotation flag and its tag of the logical structure.
- A mark with no such glyph is left out and the glyphs of its appearance stay.
- A second seated mark of the same state on the same box, as a widget listed twice gives, is left out together with its appearance.
- Seating the marks of a page stops once its work passes a fixed multiple of the glyphs and marks of the page, and the marks left are left out with their appearances kept.
- A free text annotation with no usable normal appearance, meaning no `/AP /N` or one that is not a stream, draws its `/Contents`, decoded as a PDF text string, inside its `/Rect` as UTF-16 codes of a built-in two-byte font that carry their own Unicode text, and one that has an appearance is read only from it.
- A free text annotation breaks lines only at the line breaks of its `/Contents`, sets its size from its own `/DA`, uses 12 points when the size is missing or zero, follows its `/Q` and its `/Rotate` in quarter turns, and draws characters beyond Latin-1 as they are.
- A free text annotation is drawn whatever its opacity `/CA`, like every other text of the page.
- The rich text `/RC` of a free text annotation is not read, and the pop-up text and the `/Contents` of any other annotation are not text of the page.
- A push button is a control that acts and is not text of the page, so its appearance and its `/MK /CA` caption are never read, whether the button has an appearance or not.

## Open

- A check box whose nearest glyph on its line lies further than a line break away, such as a box in a column of boxes under a heading, stands as a line of its own.
- A value in a font with a composite or custom encoding is not placed when it has no appearance.
