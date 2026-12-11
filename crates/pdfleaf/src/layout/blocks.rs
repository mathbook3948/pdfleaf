use crate::layout::Line;
use crate::layout::Rect;
use crate::layout::Table;
use crate::text::Direction;
use crate::work;

const MAX_LINE_PITCH: f64 = 1.55;
const MAX_LOOSE_PITCH: f64 = 1.8;
const LEADING_STEP: f64 = 0.05;
const LEADING_SLACK: f64 = 0.1;
const MIN_LEADING_SAMPLES: u32 = 3;
const MIN_WRAP_WIDTH: f64 = 5.0;
const MAX_TYPES: usize = 16;
const MAX_WORD_WIDTH: f64 = 4.0;
const MAX_WRAP_SHIFT: f64 = 3.0;
const MAX_SIZE_RATIO: f64 = 1.08;
const SHORT_LINE: f64 = 0.15;
const INDENT: f64 = 0.8;
const SAME_EDGE: f64 = 0.1;
const BESIDE: f64 = 2.0;
const RUN_GAP: f64 = 3.0;
const SET_APART: f64 = 1.0 / 3.0;
const OWN_MARGIN_LINES: usize = 2 * MIN_LEADING_SAMPLES as usize;
const SAME_CENTER: f64 = 0.5;
const OPEN_BLOCKS_SCANNED: usize = 32;

/// Lines that read as one unit, such as a paragraph, a heading, or a list.
///
/// A `tilted` block is text set at an angle, and a `figure` block holds the labels of a chart or
/// a diagram. Neither is a heading, page furniture, or a footnote. A `vertical` block is set in
/// vertical writing mode, its glyphs upright in columns that advance down the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextBlock {
    pub(crate) lines: Vec<Line>,
    pub(crate) rect: Rect,
    pub(crate) tilted: bool,
    pub(crate) direction: Direction,
    pub(crate) figure: bool,
    pub(crate) code: bool,
    pub(crate) vertical: bool,
}

/// One unit of reading order: a block of text or a table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Text(TextBlock),
    Table(Table),
}

impl Block {
    /// The box the block takes on the page.
    pub(crate) fn rect(&self) -> Rect {
        match self {
            Block::Text(block) => block.rect,
            Block::Table(table) => table.rect,
        }
    }

    /// The text of the block, if it is not a table.
    pub(crate) fn as_text(&self) -> Option<&TextBlock> {
        match self {
            Block::Text(block) => Some(block),
            Block::Table(_) => None,
        }
    }

    /// About how many bytes the block holds.
    pub(crate) fn weight(&self) -> usize {
        match self {
            Block::Text(block) => {
                std::mem::size_of::<TextBlock>()
                    + (block.lines.capacity() - block.lines.len()) * std::mem::size_of::<Line>()
                    + block.lines.iter().map(Line::weight).sum::<usize>()
            }
            Block::Table(table) => {
                std::mem::size_of::<Table>()
                    + table.cells.capacity() * std::mem::size_of::<crate::layout::tables::Cell>()
                    + table
                        .cells
                        .iter()
                        .flat_map(|cell| &cell.lines)
                        .map(Line::weight)
                        .sum::<usize>()
            }
        }
    }

    /// Lets go of what laying the lines of the block out left behind, and of the room it was
    /// built in.
    pub(crate) fn slim(&mut self) {
        match self {
            Block::Text(block) => {
                block.lines.shrink_to_fit();
                block.lines.iter_mut().for_each(Line::slim);
            }
            Block::Table(table) => {
                table.cells.shrink_to_fit();
                table
                    .cells
                    .iter_mut()
                    .flat_map(|cell| cell.lines.iter_mut())
                    .for_each(Line::slim);
            }
        }
    }

    /// Every line of the block, a table's cells in row-major order.
    pub(crate) fn lines(&self) -> Vec<&Line> {
        match self {
            Block::Text(block) => block.lines.iter().collect(),
            Block::Table(table) => table.cells.iter().flat_map(|cell| &cell.lines).collect(),
        }
    }
}

impl TextBlock {
    /// Whether the block may be a heading, page furniture, or a footnote, which text set at an
    /// angle, the labels of a figure, and the lines of a listing are not.
    pub(crate) fn is_structural(&self) -> bool {
        !self.tilted && !self.figure && !self.code
    }

    /// Whether the glyphs of the block are turned a quarter, as the stamp down the side of a
    /// preprint is, which text in vertical writing mode is not.
    pub(crate) fn is_turned(&self) -> bool {
        self.direction.is_turned() && !self.vertical
    }

    /// The box the block takes on the page. A block of a quarter-turned group is laid out in the
    /// frame where it reads left to right, so its box is turned back onto the page.
    pub(crate) fn page_rect(&self) -> Rect {
        if !self.direction.is_turned() {
            return self.rect;
        }
        let Rect { x0, y0, x1, y1 } = self.rect;
        let (ax, ay) = self.direction.onto_page(x0, y0);
        let (bx, by) = self.direction.onto_page(x1, y1);
        Rect {
            x0: ax.min(bx),
            y0: ay.min(by),
            x1: ax.max(bx),
            y1: ay.max(by),
        }
    }

    /// The lines of a figure block cut into the rows they were set in.
    pub(crate) fn rows(&self) -> Vec<&[Line]> {
        super::figures::rows(&self.lines)
    }

    fn new(line: Line) -> TextBlock {
        TextBlock {
            rect: line.rect,
            lines: vec![line],
            tilted: false,
            direction: Direction::Rightward,
            figure: false,
            code: false,
            vertical: false,
        }
    }

    fn continues_with(&self, line: &Line, leading: &Leading) -> bool {
        let Some(last) = self.lines.last() else {
            return false;
        };
        let size = last.size.max(line.size).max(1.0);
        let pitch = last.baseline - line.baseline;
        let ratio = last.size.max(line.size) / last.size.min(line.size).max(0.01);
        let limit = leading.limit(last);
        pitch > 0.0
            && pitch <= limit * size
            && (pitch <= MAX_LINE_PITCH * size
                || (!last.ends_in_set_apart_cell()
                    && !starts_item(line)
                    && leading
                        .margin(last)
                        .is_some_and(|margin| wraps_onto(last, line, margin))))
            && !last.ends_in_page_number()
            && ratio <= MAX_SIZE_RATIO
            && last.rect.horizontal_overlap(&line.rect) > 0.0
            && !self.starts_paragraph(last, line, size)
    }

    /// Whether the block sits right below `above` in the same style and size, so that a reader
    /// takes the two for parts of one passage, such as the lines of a quotation that broke into
    /// blocks.
    pub(crate) fn stacks_under(&self, above: &TextBlock) -> bool {
        let (Some(last), Some(first)) = (above.lines.last(), self.lines.first()) else {
            return false;
        };
        let size = last.size.max(first.size).max(1.0);
        let pitch = last.baseline - first.baseline;
        pitch > 0.0
            && pitch <= MAX_LOOSE_PITCH * size
            && style_of(last) == style_of(first)
            && same_size(last.size, first.size)
            && last.rect.horizontal_overlap(&first.rect) > 0.0
    }

    fn starts_paragraph(&self, last: &Line, line: &Line, size: f64) -> bool {
        let flush = (line.rect.x0 - self.rect.x0).abs() <= SAME_EDGE * size;
        if !flush && Self::is_centered_with(last, line, size) {
            return false;
        }
        let ends_short = last.rect.x1 < self.rect.x1 - SHORT_LINE * self.rect.width();
        let indented = line.rect.x0 - self.rect.x0 > INDENT * size;
        if self.lines.len() > 1 && ends_short && indented {
            return true;
        }
        let edge = self.rect.x1.max(line.rect.x1);
        !last.text.ends_with('-') && !last.is_full_before(line, edge)
    }

    fn is_centered_with(last: &Line, line: &Line, size: f64) -> bool {
        let left = line.rect.x0 - last.rect.x0;
        let right = last.rect.x1 - line.rect.x1;
        let apart = |margin: f64| margin.abs() > SAME_EDGE * size;
        apart(left) && apart(right) && (left - right).abs() <= SAME_CENTER * size
    }

    fn push(&mut self, line: Line) {
        self.rect = self.rect.union(line.rect);
        self.lines.push(line);
    }
}

fn wraps_onto(last: &Line, line: &Line, margin: Margin) -> bool {
    let size = last.size.max(line.size).max(1.0);
    let left_of_marker = line.rect.x0 < last.rect.x0 - SAME_EDGE * size && starts_item(last);
    !left_of_marker
        && last.rect.width() >= MIN_WRAP_WIDTH * size
        && if margin.spaced {
            last.is_full_before(line, margin.edge)
        } else {
            last.is_full_before_any_character(line, margin.edge)
        }
}

#[derive(Clone, Copy, Debug)]
struct Margin {
    edge: f64,
    spaced: bool,
}

fn starts_item(line: &Line) -> bool {
    crate::list::Marker::parse(&line.text).is_some()
}

#[derive(Debug, Default)]
struct Leading {
    kinds: Vec<Type>,
    placed: Vec<(f64, Rect)>,
    area: Option<f64>,
}

#[derive(Debug)]
struct Type {
    size: f64,
    style: (bool, bool),
    steps: Vec<(i64, u32)>,
    limit: f64,
    spans: Vec<(f64, f64)>,
    columns: Vec<Column>,
    rows: Vec<(f64, f64, f64)>,
    stacks: Vec<Stack>,
    tolerance: f64,
    spaced: bool,
    word_width: f64,
    words: u32,
}

impl Type {
    fn is(&self, line: &Line) -> bool {
        self.style == style_of(line) && same_size(self.size, line.size)
    }

    fn new(line: &Line) -> Type {
        Type {
            size: line.size,
            style: style_of(line),
            steps: Vec::new(),
            limit: MAX_LINE_PITCH,
            spans: Vec::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            stacks: Vec::new(),
            tolerance: 0.0,
            spaced: false,
            word_width: 0.0,
            words: 0,
        }
    }

    fn note(&mut self, line: &Line) {
        self.rows.push((line.rect.x0, line.baseline, line.rect.x1));
        if line.rect.width() >= MIN_WRAP_WIDTH * line.size.max(1.0) {
            self.spans.push((line.rect.x0, line.rect.x1));
        }
        if line.words.len() > 1 {
            self.word_width += line.words.iter().map(|(x0, x1)| x1 - x0).sum::<f64>();
            self.words += line.words.len() as u32;
        }
    }

    fn settle(&mut self) {
        let size = self.size.max(1.0);
        let word = self.word_width / f64::from(self.words.max(1));
        (self.tolerance, self.spaced) = if self.words > 0 && word <= MAX_WORD_WIDTH * size {
            (word.max(size), true)
        } else {
            (size, false)
        };
        self.spans
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        work::add(self.spans.len());
        self.settle_stacks(size);
        let mut spans = std::mem::take(&mut self.spans).into_iter();
        let Some((x0, x1)) = spans.next() else {
            return;
        };
        let mut column = Column::new(x0, x1);
        for (x0, x1) in spans {
            if x0 < column.x1 {
                column.x1 = column.x1.max(x1);
                column.ends.push(x1);
            } else {
                let done = std::mem::replace(&mut column, Column::new(x0, x1));
                self.columns.push(done.settled(self.tolerance));
            }
        }
        self.columns.push(column.settled(self.tolerance));
    }

    fn settle_stacks(&mut self, size: f64) {
        let edge = SAME_EDGE * size;
        let mut rows = std::mem::take(&mut self.rows);
        rows.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut at = 0;
        while at < rows.len() {
            let mut end = at + 1;
            while end < rows.len() && rows[end].0 - rows[at].0 <= edge {
                end += 1;
            }
            let group = &mut rows[at..end];
            group.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
            let mut run: Option<Stack> = None;
            for &(x0, baseline, x1) in group.iter() {
                match run
                    .as_mut()
                    .filter(|run| run.bottom - baseline <= RUN_GAP * size)
                {
                    Some(run) => run.extend(baseline, x0, x1, size),
                    None => {
                        let mut fresh = Stack::new(x0, baseline);
                        fresh.extend(baseline, x0, x1, size);
                        let done = run.replace(fresh);
                        self.stacks
                            .extend(done.map(|done| done.settled(self.tolerance)));
                    }
                }
            }
            self.stacks
                .extend(run.map(|run| run.settled(self.tolerance)));
            at = end;
        }
        work::add(rows.len());
        self.stacks
            .sort_unstable_by(|a, b| a.x0.total_cmp(&b.x0).then(b.top.total_cmp(&a.top)));
    }

    fn agreed_step(&self) -> Option<i64> {
        let total: u32 = self.steps.iter().map(|(_, count)| count).sum();
        let agrees = |count: u32| count >= MIN_LEADING_SAMPLES && count * 2 >= total;
        let at = |step: i64| {
            self.steps
                .iter()
                .find(|(seen, _)| *seen == step)
                .map_or(0, |(_, count)| *count)
        };
        let majority = self
            .steps
            .iter()
            .filter(|(_, count)| agrees(*count))
            .max_by_key(|(step, count)| (*count, std::cmp::Reverse(*step)));
        if let Some((step, _)) = majority {
            return Some(*step);
        }
        let (step, count) = self
            .steps
            .iter()
            .map(|(step, count)| (*step, count + at(step - 1)))
            .max_by_key(|(step, count)| (*count, std::cmp::Reverse(*step)))?;
        agrees(count).then_some(step)
    }

    fn run_of(&self, line: &Line) -> Option<usize> {
        work::add(1);
        let edge = SAME_EDGE * self.size.max(1.0);
        let from = self
            .stacks
            .partition_point(|stack| stack.x0 + edge < line.rect.x0);
        self.stacks
            .get(from..)?
            .iter()
            .take_while(|stack| (stack.x0 - line.rect.x0).abs() <= edge)
            .position(|stack| stack.bottom <= line.baseline && line.baseline <= stack.top)
            .map(|at| from + at)
    }

    fn margin(&self, line: &Line) -> Option<Margin> {
        work::add(1);
        let center = (line.rect.x0 + line.rect.x1) / 2.0;
        let at = self.columns.partition_point(|column| column.x1 <= center);
        let column = self.columns.get(at).filter(|column| column.x0 <= center)?;
        let from = column
            .ends
            .partition_point(|end| *end < line.rect.x1 - self.tolerance);
        let anchor = *column.anchors.get(from)?;
        Some(Margin {
            edge: *column.reach.get(anchor)?,
            spaced: self.spaced,
        })
    }
}

#[derive(Debug)]
struct Stack {
    x0: f64,
    top: f64,
    bottom: f64,
    column: Column,
    measure: Option<f64>,
    filled: u32,
}

impl Stack {
    fn new(x0: f64, baseline: f64) -> Stack {
        Stack {
            x0,
            top: baseline,
            bottom: baseline,
            column: Column {
                x0,
                x1: x0,
                ends: Vec::new(),
                anchors: Vec::new(),
                reach: Vec::new(),
            },
            measure: None,
            filled: 0,
        }
    }

    fn wraps(&self) -> bool {
        self.filled >= MIN_LEADING_SAMPLES
    }

    fn extend(&mut self, baseline: f64, x0: f64, x1: f64, size: f64) {
        self.bottom = baseline;
        if x1 - x0 >= MIN_WRAP_WIDTH * size {
            self.column.x1 = self.column.x1.max(x1);
            self.column.ends.push(x1);
        }
    }

    fn settled(mut self, tolerance: f64) -> Stack {
        self.column = self.column.settled(tolerance);
        let column = &self.column;
        self.measure = column
            .anchors
            .iter()
            .rposition(|anchor| *anchor < column.ends.len())
            .and_then(|last| column.reach.get(column.anchors[last]).copied());
        self
    }
}

#[derive(Debug)]
struct Column {
    x0: f64,
    x1: f64,
    ends: Vec<f64>,
    anchors: Vec<usize>,
    reach: Vec<f64>,
}

impl Column {
    fn new(x0: f64, x1: f64) -> Column {
        Column {
            x0,
            x1,
            ends: vec![x1],
            anchors: Vec::new(),
            reach: Vec::new(),
        }
    }

    fn settled(mut self, tolerance: f64) -> Column {
        self.ends.sort_unstable_by(f64::total_cmp);
        let count = self.ends.len();
        self.anchors = vec![count; count + 1];
        self.reach = self.ends.clone();
        let mut low = 0;
        let mut high = 0;
        for at in 0..count {
            let end = self.ends[at];
            while self.ends[low] < end - tolerance {
                low += 1;
            }
            while high < count && self.ends[high] <= end + tolerance {
                high += 1;
            }
            if high - low >= MIN_LEADING_SAMPLES as usize {
                self.anchors[at] = at;
            }
        }
        for at in (0..count).rev() {
            if self.anchors[at] == count {
                self.anchors[at] = self.anchors[at + 1];
            }
            if at + 1 < count && self.ends[at + 1] - self.ends[at] <= tolerance {
                self.reach[at] = self.reach[at + 1];
            }
        }
        self
    }
}

fn style_of(line: &Line) -> (bool, bool) {
    (line.font.bold, line.font.italic)
}

fn same_size(a: f64, b: f64) -> bool {
    a.max(b) / a.min(b).max(0.01) <= MAX_SIZE_RATIO
}

impl Leading {
    fn of(lines: &[Line], area: Option<f64>) -> Leading {
        let mut leading = Leading {
            area,
            ..Leading::default()
        };
        for line in lines {
            let kind = match leading.kinds.iter().position(|kind| kind.is(line)) {
                Some(kind) => kind,
                None if leading.kinds.len() >= MAX_TYPES => continue,
                None => {
                    leading.kinds.push(Type::new(line));
                    leading.kinds.len() - 1
                }
            };
            leading.kinds[kind].note(line);
        }
        for kind in &mut leading.kinds {
            kind.settle();
        }
        leading.placed = lines
            .iter()
            .map(|line| (line.baseline, line.rect))
            .collect();
        leading.placed.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        work::add(leading.placed.len());
        for (at, line) in lines.iter().enumerate() {
            let from = at.saturating_sub(OPEN_BLOCKS_SCANNED);
            work::add(at - from + 1);
            let size = line.size.max(1.0);
            let window = &lines[from..at];
            let above = window.iter().rev().find(|above| {
                let pitch = above.baseline - line.baseline;
                pitch > 0.0
                    && pitch <= MAX_LOOSE_PITCH * size
                    && style_of(above) == style_of(line)
                    && same_size(above.size, line.size)
                    && above.rect.horizontal_overlap(&line.rect) > 0.0
                    && line.rect.x0 >= above.rect.x0 - SAME_EDGE * size
                    && line.rect.x0 - above.rect.x0 <= MAX_WRAP_SHIFT * size
            });
            let Some(above) = above else {
                continue;
            };
            if !leading
                .margin(above)
                .is_some_and(|margin| wraps_onto(above, line, margin))
            {
                continue;
            }
            let step = ((above.baseline - line.baseline) / size / LEADING_STEP).round() as i64;
            let Some(kind) = leading.kinds.iter().position(|kind| kind.is(line)) else {
                continue;
            };
            let steps = &mut leading.kinds[kind].steps;
            match steps.iter_mut().find(|(seen, _)| *seen == step) {
                Some((_, count)) => *count += 1,
                None => steps.push((step, 1)),
            }
        }
        for kind in &mut leading.kinds {
            if let Some(step) = kind.agreed_step() {
                let pitch = step as f64 * LEADING_STEP + LEADING_SLACK;
                kind.limit = pitch.clamp(MAX_LINE_PITCH, MAX_LOOSE_PITCH);
            }
            work::add(kind.steps.len());
        }
        leading
    }

    fn margin(&self, line: &Line) -> Option<Margin> {
        self.kinds
            .iter()
            .find(|kind| kind.is(line))
            .and_then(|kind| kind.margin(line))
    }

    fn tally(&mut self, lines: &[Line]) {
        let mut chain: Vec<Vec<u32>> = self
            .kinds
            .iter()
            .map(|kind| vec![0; kind.stacks.len()])
            .collect();
        for line in lines {
            let Some(at) = self.kinds.iter().position(|kind| kind.is(line)) else {
                continue;
            };
            let kind = &mut self.kinds[at];
            let Some(run) = kind.run_of(line) else {
                continue;
            };
            let reach = kind.stacks[run]
                .measure
                .map(|measure| measure - kind.tolerance);
            let length = &mut chain[at][run];
            *length = match reach {
                Some(reach) if line.rect.x1 >= reach => *length + 1,
                _ => 0,
            };
            let stack = &mut kind.stacks[run];
            stack.filled = stack.filled.max(*length);
        }
    }

    fn column_edge(&self, line: &Line) -> Option<f64> {
        let kind = self.kinds.iter().find(|kind| kind.is(line))?;
        let stack = &kind.stacks[kind.run_of(line)?];
        match stack.measure? {
            measure if stack.wraps() => Some(measure),
            _ if line.mono.is_some() => self.area,
            _ => None,
        }
    }

    fn keep_breaks(&self, block: TextBlock) -> Vec<TextBlock> {
        let Some(first) = block.lines.first() else {
            return vec![block];
        };
        let size = first.size.max(1.0);
        let flush = block
            .lines
            .iter()
            .all(|line| (line.rect.x0 - block.rect.x0).abs() <= SAME_EDGE * size);
        let Some(edge) = self
            .column_edge(first)
            .filter(|_| block.lines.len() > 1 && flush)
        else {
            return vec![block];
        };
        let short = block.rect.x1 < edge - SET_APART * (edge - block.rect.x0);
        let beside = block
            .lines
            .iter()
            .filter(|line| self.is_beside(line, edge, size))
            .count();
        if !short || beside * 2 > block.lines.len() || self.has_own_margin(&block, first) {
            return vec![block];
        }
        let mut split: Vec<TextBlock> = Vec::new();
        for line in block.lines {
            let joins = split
                .last()
                .and_then(|open| open.lines.last())
                .is_some_and(|above| {
                    above.text.ends_with('-') || above.is_full_before(&line, edge)
                });
            match split.last_mut() {
                Some(open) if joins => open.push(line),
                _ => split.push(TextBlock::new(line)),
            }
        }
        split
    }

    fn has_own_margin(&self, block: &TextBlock, first: &Line) -> bool {
        let size = first.size.max(1.0);
        let tolerance = self
            .kinds
            .iter()
            .find(|kind| kind.is(first))
            .map_or(size, |kind| kind.tolerance);
        work::add(self.placed.len());
        let mut chain = 0;
        let mut at = f64::NAN;
        for (baseline, rect) in &self.placed {
            if (rect.x0 - block.rect.x0).abs() > SAME_EDGE * size {
                continue;
            }
            let stops = (rect.x1 - block.rect.x1).abs() <= tolerance;
            let joined = baseline - at <= RUN_GAP * size;
            chain = if stops && joined {
                chain + 1
            } else {
                u32::from(stops)
            };
            at = *baseline;
            if chain as usize >= OWN_MARGIN_LINES {
                return true;
            }
        }
        false
    }

    fn is_beside(&self, last: &Line, edge: f64, size: f64) -> bool {
        let reach = BESIDE * size;
        let from = self
            .placed
            .partition_point(|(baseline, _)| *baseline < last.baseline - reach);
        self.placed[from..]
            .iter()
            .take_while(|(baseline, _)| *baseline <= last.baseline + reach)
            .any(|(_, rect)| {
                let level = rect.y1.min(last.rect.y1) - rect.y0.max(last.rect.y0);
                rect.x0 > last.rect.x1 && rect.x0 < edge && level > 0.0
            })
    }

    fn limit(&self, line: &Line) -> f64 {
        self.kinds
            .iter()
            .find(|kind| kind.is(line))
            .map_or(MAX_LINE_PITCH, |kind| kind.limit)
    }
}

/// Stacks lines into blocks, each line joining the nearest block it continues directly below.
pub(crate) fn build(lines: Vec<Line>) -> Vec<TextBlock> {
    build_within(lines, None)
}

/// Like `build`, with the right edge of the page's text area, which fixed pitch lines that no
/// prose around them measures are held against.
pub(crate) fn build_within(mut lines: Vec<Line>, area: Option<f64>) -> Vec<TextBlock> {
    work::add(lines.len());
    lines.sort_by(|a, b| {
        b.baseline
            .total_cmp(&a.baseline)
            .then(a.rect.x0.total_cmp(&b.rect.x0))
    });
    let mut leading = Leading::of(&lines, area);
    leading.tally(&lines);
    let mut blocks: Vec<TextBlock> = Vec::new();
    for line in lines {
        work::add(blocks.len().min(OPEN_BLOCKS_SCANNED) + 1);
        let target = blocks
            .iter_mut()
            .rev()
            .take(OPEN_BLOCKS_SCANNED)
            .filter(|block| block.continues_with(&line, &leading))
            .min_by(|a, b| distance(a, &line).total_cmp(&distance(b, &line)));
        match target {
            Some(block) => block.push(line),
            None => blocks.push(TextBlock::new(line)),
        }
    }
    blocks
        .into_iter()
        .flat_map(|block| leading.keep_breaks(block))
        .collect()
}

fn distance(block: &TextBlock, line: &Line) -> f64 {
    block
        .lines
        .last()
        .map(|last| (last.baseline - line.baseline).abs() + (last.rect.x0 - line.rect.x0).abs())
        .unwrap_or(f64::INFINITY)
}

#[cfg(test)]
#[path = "blocks.test.rs"]
mod tests;
