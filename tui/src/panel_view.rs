//! Draws the game page: one column in a pop-up over the games list. The
//! Status box says whether the fix is in and lists any check that needs a
//! look, then the game's choices in numbered boxes (in the order the script
//! asks them). While work runs, its progress and then how it ended take the
//! choices' place.

use crate::engine::game_settings::{Category, Fix, Status};
use crate::engine::identify::Store;
use crate::engine::install::Engine;
use crate::engine::installed::OverrideKind;
use crate::panel::{Button, Item, Panel, Row, Screen};
use crate::theme;
use crate::ui::{boxed, boxed_line, gutter};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};
use ratatui::Frame;

/// The page's width, border included: fixed, and wide enough that the
/// longest row title and option label show in full beside " (detected)"
/// (checked by a test), the same as the other pop-ups' `POPUP_W`.
pub const LEFT_W: u16 = 90;
/// The Status box's tallest, border included, so the choices keep room.
const STATUS_MAX_H: u16 = 8;
/// A check's line: the badge, then the label column.
const BADGE_W: usize = 7;
const LABEL_W: usize = 10;

/// Words wrapped at `width`; a word longer than that is cut across lines
/// rather than run off the edge. A path is cut by character only, so a space
/// in a folder's name ("Quake 4") doesn't leave its last word on a line alone.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    if text.starts_with('/') || text.starts_with("~/") {
        let chars: Vec<char> = text.chars().collect();
        return chars
            .chunks(width)
            .map(|c| c.iter().collect::<String>())
            .collect();
    }
    crate::settings::wrap(text, width, "")
        .into_iter()
        .flat_map(|line| {
            let chars: Vec<char> = line.chars().collect();
            chars
                .chunks(width)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The page's pop-up: `LEFT_W` wide, centred, a row short of the body at top
/// and bottom. Always that tall, so its buttons sit on the same row as the
/// details screen's Install button under it.
pub fn page_area(_p: &Panel, area: Rect) -> Rect {
    popup(area, LEFT_W, page_height(area))
}

/// How tall the page is in `area`: all of it but a row top and bottom.
pub fn page_height(area: Rect) -> u16 {
    if area.height > 12 {
        area.height - 2
    } else {
        area.height
    }
}

/// Draws the page as a pop-up over `area`, the whole body.
pub fn draw(f: &mut Frame, p: &Panel, area: Rect) {
    let page = page_area(p, area);
    crate::ui::open_popup(f, page);
    draw_middle(f, p, page);
    if p.list.is_some() {
        draw_list(f, p, area);
    }
    if let Some(q) = &p.question {
        match q.kind {
            crate::panel::Ask::YesNo => draw_question(f, &q.text, &q.ask, q.yes, area),
            crate::panel::Ask::Countdown(at) => {
                // Rounded up, so it starts at 25 and never shows 0.
                let left = at.saturating_duration_since(std::time::Instant::now());
                let secs = left.as_millis().div_ceil(1000).max(1);
                let footer = format!("Yes in {secs}s");
                let buttons = [("Yes", q.yes), ("No", !q.yes)];
                draw_popup(f, &q.text, &q.ask, &buttons, Some(&footer), area);
            }
            crate::panel::Ask::Waiting => {
                draw_popup(f, &q.text, &q.ask, &[("Skip", true)], None, area);
            }
        }
    }
}

/// The middle column: the EAX fix and Status boxes, the choices (or the
/// confirm and uninstall screens), a line of help for what has focus, and the
/// buttons.
fn draw_middle(f: &mut Frame, p: &Panel, area: Rect) {
    // Cyan while it's the top layer; a pop-up over it greys it.
    let block = boxed_line(title(p)).border_style(theme::key());
    let inner = block.inner(area);
    f.render_widget(block, area);
    let status = status_card_lines(p, usize::from(inner.width.saturating_sub(2)));
    let status_h = (u16::try_from(status.len()).unwrap_or(u16::MAX) + 2).min(STATUS_MAX_H);
    let [banner, inner] =
        Layout::vertical([Constraint::Length(status_h), Constraint::Min(0)]).areas(inner);
    f.render_widget(Paragraph::new(status).block(boxed("Status")), banner);
    let help = help_text(p);
    let help_rows = if help.is_empty() {
        0
    } else {
        rows_of(&[Line::from(help.as_str())], inner.width.saturating_sub(4)).min(3) + 2
    };
    let [body, help_area, buttons] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(help_rows),
        Constraint::Length(1),
    ])
    .areas(inner);
    match &p.screen {
        Screen::Main => draw_choices(f, p, body),
        Screen::Run(r) => draw_run(f, p, r, body),
        Screen::Confirm {
            title,
            heading,
            lines,
            jobs,
        } => boxed_text(
            f,
            title,
            confirm_lines(heading, lines, jobs.is_empty()),
            body,
        ),
        Screen::Uninstall(u) => boxed_text(f, "Uninstall", uninstall_lines(p, u), body),
    }
    if help_rows > 0 {
        f.render_widget(
            Paragraph::new(help)
                .wrap(Wrap { trim: true })
                .block(plain())
                .style(theme::dim()),
            help_area,
        );
    }
    draw_buttons(f, p, buttons);
}

/// One numbered box on the page: its title, its lines, and the line that
/// has focus, if any.
struct PageBox {
    title: String,
    lines: Vec<Line<'static>>,
    /// The focused item's first and last line: a setting that's opened up
    /// takes several.
    focus: Option<(usize, usize)>,
}

/// The row names' column, and the dropdown field's text width: as wide as the
/// longest option on the page, so picking a value never moves anything, but no
/// wider than the column leaves room for.
pub(crate) fn field_geometry(p: &Panel, width: usize) -> (usize, usize) {
    let title_w = p.rows().map(|r| r.title.chars().count()).max().unwrap_or(0) + 2;
    let longest = p
        .rows()
        .flat_map(|r| r.options.iter().map(|o| o.label.chars().count()))
        .max()
        .unwrap_or(0);
    // Box borders, the gutter, "[ " and " ▾ ]", and " (detected)" after it.
    let room = width.saturating_sub(2 + 2 + title_w + 6 + 11).max(8);
    (title_w, longest.min(room))
}

/// A row's value as a dropdown field, `[ value ▾ ]`, then "(detected)" in green
/// when the value came from the PC or the profile. The value is green when
/// detected, yellow when changed; the focused field's chevron is cyan.
fn field_spans(r: &Row, sel: bool, field_w: usize) -> Vec<Span<'static>> {
    let frame = Style::new().fg(theme::LABEL);
    let value_style = if r.chosen != r.original {
        Style::new()
            .fg(Color::LightYellow)
            .add_modifier(Modifier::BOLD)
    } else if r.shows_detected() {
        theme::green()
    } else if sel {
        Style::new().fg(theme::SELECT_TEXT)
    } else {
        Style::new()
    };
    let value = truncate(r.value(), field_w);
    let pad = field_w.saturating_sub(value.chars().count());
    let mut out = vec![
        Span::styled("[ ", frame),
        Span::styled(value, value_style),
        Span::raw(" ".repeat(pad)),
        Span::styled(" ▾", if sel { theme::key() } else { frame }),
        Span::styled(" ]", frame),
    ];
    if r.shows_detected() {
        out.push(Span::styled(" (detected)", theme::green()));
    }
    out
}

fn selected_bg(sel: bool) -> Style {
    if sel {
        Style::new().bg(theme::SELECT_BG)
    } else {
        Style::new()
    }
}

fn choice_boxes(p: &Panel, width: usize) -> Vec<PageBox> {
    let focus = p.focused();
    let (title_w, field_w) = field_geometry(p, width);
    let mut boxes: Vec<PageBox> = p
        .sections
        .iter()
        .enumerate()
        .map(|(si, sec)| {
            let mut at = None;
            let lines = sec
                .rows
                .iter()
                .enumerate()
                .map(|(ri, r)| {
                    let sel = focus == Some(Item::Choice(si, ri));
                    if sel {
                        at = Some(ri);
                    }
                    let name = if sel {
                        Style::new().fg(theme::SELECT_TEXT)
                    } else {
                        Style::new().fg(theme::FILTER_LABEL)
                    };
                    let mut spans = vec![
                        gutter(sel),
                        Span::styled(format!("{:title_w$}", r.title), name),
                    ];
                    spans.extend(field_spans(r, sel, field_w));
                    Line::from(spans).style(selected_bg(sel))
                })
                .collect();
            PageBox {
                title: sec.title.to_string(),
                lines,
                focus: at.map(|a| (a, a)),
            }
        })
        .collect();
    let audio: Vec<usize> = (0..p.fixes.len())
        .filter(|&i| p.fixes[i].category == Category::Audio)
        .collect();
    let optional: Vec<usize> = (0..p.fixes.len())
        .filter(|&i| p.fixes[i].category != Category::Audio)
        .collect();
    if p.fixes.is_empty() {
        let text = if p.game.is_some() {
            "This game has no settings to change."
        } else {
            "There's no profile for this game, so there are no settings to change."
        };
        boxes.push(PageBox {
            title: "Game settings".into(),
            lines: wrap(text, width.saturating_sub(4).max(1))
                .into_iter()
                .map(|l| Line::from(Span::styled(format!(" {l}"), theme::dim())))
                .collect(),
            focus: None,
        });
    }
    for (title, list) in [("Audio settings", audio), ("Optional settings", optional)] {
        if list.is_empty() {
            continue;
        }
        let (lines, at) = setting_lines(p, &list, width.saturating_sub(2));
        boxes.push(PageBox {
            title: title.into(),
            lines,
            focus: at,
        });
    }
    for (n, b) in boxes.iter_mut().enumerate() {
        b.title = format!("{}. {}", n + 1, b.title);
    }
    boxes
}

/// A setting's state, for one that can't be ticked; None for the rest.
fn setting_state(fix: &Fix, game: &str) -> Option<String> {
    match fix.status {
        Status::Missing => Some(format!(
            "Needs {}, which {game} creates the first time it runs",
            fix.missing_file.as_deref().unwrap_or("its settings file")
        )),
        Status::Already => Some("Already set".into()),
        Status::Absent => Some(format!(
            "This version of {game} has no {}",
            fix.absent_files
                .first()
                .map_or("file this setting changes", String::as_str)
        )),
        _ => None,
    }
}

/// The game's settings in `list`, laid out as the settings pane does: each
/// title with its tested tag on the right, then what it changes. The focused
/// one (and any with three keys or fewer) lists every key under its file, one
/// per line with the arrows lined up; the rest say how many keys each file
/// gets. A blank line between settings.
fn setting_lines(
    p: &Panel,
    list: &[usize],
    width: usize,
) -> (Vec<Line<'static>>, Option<(usize, usize)>) {
    let selected = match p.focused() {
        Some(Item::Setting(i)) => Some(i),
        _ => None,
    };
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut at: Option<(usize, usize)> = None;
    for (n, &i) in list.iter().enumerate() {
        // The focused setting runs to the line before the next one starts.
        if let Some((start, _)) = at.filter(|_| n > 0 && selected == Some(list[n - 1])) {
            at = Some((start, lines.len().saturating_sub(1)));
        }
        let fix = &p.fixes[i];
        let sel = selected == Some(i);
        let bg = selected_bg(sel);
        if n > 0 {
            lines.push(Line::raw(""));
        }
        if sel {
            at = Some((lines.len(), lines.len()));
        }
        let mark = if !Panel::tickable(fix) {
            " – "
        } else if p.ticked.contains(&fix.title) {
            "[x]"
        } else {
            "[ ]"
        };
        let changed = p.ticked.contains(&fix.title) != p.ticked_before.contains(&fix.title);
        let title_style = if changed {
            Style::new()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD)
        } else if !Panel::tickable(fix) {
            theme::dim()
        } else if sel {
            Style::new()
                .fg(theme::SELECT_TEXT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::BOLD)
        };
        let (tag, tag_style) = if fix.untested {
            ("(unverified)", theme::note())
        } else {
            ("(verified)", theme::green())
        };
        // Gutter, mark and a space before the title; the tag at the right.
        let title_room = width.saturating_sub(2 + 4 + tag.len() + 2);
        let title = truncate(&fix.title, title_room);
        let pad = title_room.saturating_sub(title.chars().count()) + 1;
        lines.push(
            Line::from(vec![
                gutter(sel),
                Span::raw(format!("{mark} ")),
                Span::styled(title, title_style),
                Span::raw(" ".repeat(pad)),
                Span::styled(tag, tag_style),
            ])
            .style(bg),
        );
        // The selection bar is on the title only; the rest of the setting
        // keeps its background.
        let under = |text: Span<'static>, indent: usize| {
            Line::from(vec![gutter(false), Span::raw(" ".repeat(indent)), text]).style(bg)
        };
        if let Some(state) = setting_state(fix, &p.name) {
            for part in wrap(&state, width.saturating_sub(8)) {
                lines.push(under(Span::styled(part, theme::dim()), 4));
            }
            continue;
        }
        // The keys, grouped by file, in the order the setting lists them.
        let mut files: Vec<(String, Vec<&crate::engine::game_settings::ViewRow>)> = Vec::new();
        for v in &fix.view {
            let name = v
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match files.iter_mut().find(|(f, _)| *f == name) {
                Some((_, rows)) => rows.push(v),
                None => files.push((name, vec![v])),
            }
        }
        if !(sel || fix.view.len() <= 3) {
            for (file, rows) in &files {
                let n = rows.len();
                let what = if n == 1 {
                    "1 change".to_string()
                } else {
                    format!("{n} changes")
                };
                lines.push(under(
                    Span::styled(format!("{what} in {file}"), theme::dim()),
                    4,
                ));
            }
            continue;
        }
        let key_w = fix
            .view
            .iter()
            .map(|v| v.key.chars().count())
            .max()
            .unwrap_or(0);
        let applied = fix.status == Status::Applied;
        for (file, rows) in &files {
            lines.push(under(Span::styled(file.clone(), theme::dim()), 4));
            let mut section: Option<&str> = None;
            for v in rows {
                let indent = if v.section.is_empty() {
                    6
                } else {
                    if section != Some(v.section.as_str()) {
                        lines.push(under(
                            Span::styled(format!("[{}]", v.section), theme::dim()),
                            6,
                        ));
                    }
                    8
                };
                section = Some(v.section.as_str());
                let mut spans = vec![
                    gutter(false),
                    Span::raw(" ".repeat(indent)),
                    Span::raw(format!("{:key_w$}  ", v.key)),
                ];
                if applied {
                    spans.push(Span::styled(v.new.display(), theme::green()));
                } else {
                    let old = v
                        .old
                        .as_ref()
                        .map_or("(not set)".to_string(), |o| o.display());
                    spans.push(Span::styled(old, theme::dim()));
                    spans.push(Span::raw(" → "));
                    spans.push(Span::styled(v.new.display(), theme::green()));
                }
                lines.push(Line::from(spans).style(bg));
            }
        }
    }
    if let Some((start, _)) = at.filter(|_| list.last().copied() == selected) {
        at = Some((start, lines.len().saturating_sub(1)));
    }
    (lines, at)
}

/// The numbered boxes, one under another. When they're taller than the
/// column, the page scrolls to keep the focused row in view.
fn draw_choices(f: &mut Frame, p: &Panel, area: Rect) {
    if let Some(problem) = &p.problem {
        f.render_widget(
            Paragraph::new(problem.as_str())
                .wrap(Wrap { trim: true })
                .block(plain().padding(ratatui::widgets::Padding::uniform(1))),
            area,
        );
        return;
    }
    if area.width == 0 || area.height == 0 {
        return;
    }
    let boxes = choice_boxes(p, usize::from(area.width));
    draw_boxes(f, p, &boxes, area);
}

/// Numbered boxes, one under another, scrolled to keep the focus in view.
fn draw_boxes(f: &mut Frame, p: &Panel, boxes: &[PageBox], area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let total: u16 = boxes.iter().map(|b| b.lines.len() as u16 + 2).sum();
    let mut page = Buffer::empty(Rect::new(0, 0, area.width, total.max(1)));
    let mut y = 0;
    let mut focus_y = None;
    let mut focus_end = 0;
    for b in boxes {
        let h = b.lines.len() as u16 + 2;
        if let Some((at, end)) = b.focus {
            focus_y = Some(y + 1 + at as u16);
            focus_end = y + 1 + end as u16;
        }
        Paragraph::new(b.lines.clone())
            .block(boxed(&b.title))
            .render(Rect::new(0, y, area.width, h), &mut page);
        y += h;
    }
    // The focused item stays in view a row clear of the bottom, all of it when
    // it fits (an opened setting's keys), else from its first line; the
    // buttons below the boxes show the end.
    let top = match focus_y {
        Some(fy) => {
            let want_end = focus_end + 2;
            let top = want_end.saturating_sub(area.height).min(fy);
            top.min(total.saturating_sub(area.height))
        }
        None if matches!(p.focused(), Some(Item::Button(_))) => total.saturating_sub(area.height),
        None => 0,
    };
    let buf = f.buffer_mut();
    for row in 0..area.height.min(total.saturating_sub(top)) {
        for col in 0..area.width {
            buf[(area.x + col, area.y + row)] = page[(col, top + row)].clone();
        }
    }
    let more = |text: &str, at_y: u16, buf: &mut Buffer| {
        let w = text.chars().count() as u16;
        if area.width > w + 2 {
            buf.set_string(
                area.x + area.width - w - 2,
                at_y,
                text,
                Style::new().fg(theme::COUNT),
            );
        }
    };
    if top > 0 {
        more(" ↑ more ", area.y, buf);
    }
    if top + area.height < total {
        more(" ↓ more ", area.y + area.height - 1, buf);
    }
}

/// The work's progress while it runs, then how it ended, where the choices
/// were.
fn draw_run(f: &mut Frame, p: &Panel, r: &crate::panel::run::RunView, area: Rect) {
    let width = usize::from(area.width.saturating_sub(2));
    let (heading, style) = match &r.result {
        None => ("Working".to_string(), theme::white()),
        Some(fin) if fin.ok => (fin.title.clone(), theme::green()),
        Some(fin) => (fin.title.clone(), theme::label()),
    };
    let text = run_lines(r, width);
    let shown = area.height.saturating_sub(2);
    let rows = rows_of(&text, area.width.saturating_sub(2));
    let max = rows.saturating_sub(shown);
    // While work runs its end stays in view; otherwise PgUp/PgDn scroll.
    let skip = if r.finished() {
        p.info_scroll.min(max)
    } else {
        max
    };
    let block = crate::ui::boxed_line(Line::from(Span::styled(format!(" {heading} "), style)));
    f.render_widget(
        Paragraph::new(text)
            .wrap(Wrap { trim: false })
            .scroll((skip, 0))
            .block(block),
        area,
    );
}

/// One check's line: the badge, the label, then the value, wrapped under
/// its own column.
fn status_line_rows(l: &crate::panel::StatusLine, width: usize) -> Vec<Line<'static>> {
    use crate::panel::Check;
    let value_w = width.saturating_sub(1 + BADGE_W + LABEL_W).max(8);
    let pad = " ".repeat(1 + BADGE_W + LABEL_W);
    let style = match l.level {
        Check::Ok => theme::green(),
        Check::Warn => theme::label(),
        Check::Fail => Style::new()
            .fg(Color::LightRed)
            .add_modifier(Modifier::BOLD),
        Check::Unknown => theme::dim(),
    };
    wrap(&l.value, value_w)
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            if i == 0 {
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(format!("{} ", l.level.badge()), style),
                    Span::styled(
                        format!("{:LABEL_W$}", l.label),
                        Style::new().fg(theme::FILTER_LABEL),
                    ),
                    Span::raw(part),
                ])
            } else {
                Line::from(vec![Span::raw(pad.clone()), Span::raw(part)])
            }
        })
        .collect()
}

fn status_box_lines_all(lines: &[crate::panel::StatusLine], width: usize) -> Vec<Line<'static>> {
    lines
        .iter()
        .flat_map(|l| status_line_rows(l, width))
        .collect()
}

/// The Status box: whether the fix is in, then each check that needs a
/// look. The ones that came out fine aren't listed.
fn status_card_lines(p: &Panel, width: usize) -> Vec<Line<'static>> {
    use crate::panel::Check;
    let problems: Vec<crate::panel::StatusLine> = p
        .status_lines()
        .into_iter()
        .filter(|l| matches!(l.level, Check::Warn | Check::Fail))
        .collect();
    let mut out = banner_lines(p);
    out.extend(status_box_lines_all(&problems, width));
    out
}

/// Rows `lines` take, wrapped at `width`.
fn rows_of(lines: &[Line], width: u16) -> u16 {
    let w = usize::from(width.max(1));
    lines
        .iter()
        .map(|l| l.width().div_ceil(w).max(1))
        .sum::<usize>()
        .try_into()
        .unwrap_or(u16::MAX)
}

fn boxed_text(f: &mut Frame, title: &str, text: Vec<Line<'static>>, area: Rect) {
    f.render_widget(
        Paragraph::new(text)
            .wrap(Wrap { trim: false })
            .block(boxed(title)),
        area,
    );
}

/// A box with no title.
fn plain() -> ratatui::widgets::Block<'static> {
    ratatui::widgets::Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::new().fg(theme::BORDER))
}

fn title(p: &Panel) -> Line<'static> {
    let store = match (&p.facts.wine_launcher, p.facts.store) {
        (Some(w), _) => w.launcher,
        (None, Some(Store::Steam)) => "Steam",
        (None, Some(Store::Gog)) => "Heroic",
        (None, None) => "",
    };
    let mut parts = vec![Span::styled(format!(" {} ", p.name), theme::white())];
    if !store.is_empty() {
        parts.push(Span::styled(
            format!("─ {store} "),
            Style::new().fg(theme::LABEL),
        ));
    }
    Line::from(parts)
}

/// The banner's line: whether the fix is in. The game's profile says what it
/// knows about EAX.
pub fn banner_lines(p: &Panel) -> Vec<Line<'static>> {
    let dot = |style: Style, text: String| {
        Line::from(vec![
            Span::raw(" "),
            Span::styled("●", style),
            Span::raw(" "),
            Span::styled(text, style),
        ])
    };
    let dim = Style::new().fg(theme::LABEL);
    let yellow = theme::label();
    let install = match (&p.installed, &p.problem) {
        (Some(i), _) => {
            // With the versions when the install recorded them.
            let named = |name: &str, v: &Option<String>| match v {
                Some(v) => format!("{name} {v}"),
                None => name.to_string(),
            };
            let oal = named("OpenAL Soft", &i.state.openal_version);
            dot(
                theme::green(),
                match i.state.engine {
                    Engine::Dsoal => format!(
                        "{} and {oal} are installed",
                        named("DSOAL", &i.state.dsoal_version)
                    ),
                    Engine::OpenAlSoft => format!("{oal} is installed"),
                },
            )
        }
        (None, Some(_)) if p.facts.linux_build => dot(
            yellow,
            format!(
                "Can't install, because this is the Linux version of {}",
                p.name
            ),
        ),
        (None, Some(_)) => dot(
            yellow,
            format!("Can't install yet, because {} has no Wine prefix", p.name),
        ),
        (None, None) => match &p.kept {
            Some(k) => {
                let launcher: Vec<String> = std::fs::read(&k.manifest)
                    .map(|d| {
                        d.split(|&b| b == b'\n')
                            .filter(|l| l.starts_with(b"LAUNCHER:"))
                            .map(|l| String::from_utf8_lossy(l).into_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                let settings: Vec<String> = k.settings.iter().map(|g| g.title.clone()).collect();
                let kept = crate::engine::uninstall::kept_parts(&launcher, &settings);
                dot(
                    yellow,
                    format!(
                        "Partly uninstalled, as {} {} still there",
                        kept.join(" and "),
                        if kept.len() > 1 { "are" } else { "is" }
                    ),
                )
            }
            None => dot(dim, "Not installed".into()),
        },
    };
    vec![install]
}

/// One line about what's installed now.
pub fn status_line(p: &Panel) -> String {
    let Some(i) = &p.installed else {
        let dir = crate::library::tilde(&p.facts.game_dir, &p.home);
        return format!("{} is in {dir}", p.name);
    };
    let s = &i.state;
    let mut parts = vec![match s.engine {
        Engine::Dsoal => "DSOAL with OpenAL Soft".to_string(),
        Engine::OpenAlSoft => "OpenAL Soft".to_string(),
    }];
    if let Some(sp) = i.speakers() {
        parts.push(crate::panel::speakers_label(&sp));
    }
    parts.push(match s.over {
        OverrideKind::Launcher => match p.facts.launcher.as_ref().map(|t| t.launcher.label()) {
            Some(l) => format!("DLL override in {l}"),
            None => "DLL override in the launcher".into(),
        },
        OverrideKind::Registry => "DLL override in the prefix's registry".into(),
        OverrideKind::Manual => "DLL override set by hand".into(),
    });
    if s.vcrun {
        parts.push("VC++ runtime".into());
    }
    if s.eax_unified {
        parts.push("EAX Unified".into());
    }
    if p.facts.launcher.is_some() {
        parts.push(
            if p.sound_log_on {
                "sound log on"
            } else {
                "sound log off"
            }
            .into(),
        );
    }
    parts.join(" · ")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

fn confirm_lines(heading: &str, lines: &[(String, String)], nothing: bool) -> Vec<Line<'static>> {
    let mut text: Vec<Line> = Vec::new();
    if nothing {
        text.push(Line::from(
            "Nothing has changed, so there's nothing to apply.",
        ));
        return text;
    }
    // A caution goes above the usual heading, a blank line between them.
    for part in heading.split('\n') {
        text.push(Line::from(Span::styled(part.to_string(), theme::white())));
    }
    text.push(Line::from(""));
    let width = lines
        .iter()
        .map(|(a, _)| a.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    for (what, change) in lines {
        text.push(Line::from(vec![
            Span::styled(
                format!("  {what:width$}"),
                Style::new().fg(theme::FILTER_LABEL),
            ),
            Span::raw(change.clone()),
        ]));
    }
    text
}

fn uninstall_lines(p: &Panel, u: &crate::panel::UninstallView) -> Vec<Line<'static>> {
    let mut text: Vec<Line<'static>> = vec![Line::from(Span::styled(
        "Uninstalling removes:",
        theme::white(),
    ))];
    for r in &u.survey.files {
        let mut line = format!("  {}", short_path(p, &r.path));
        if r.backup.is_some() {
            line.push_str("  (the original is put back)");
        }
        text.push(Line::from(line));
    }
    if !u.survey.replaced.is_empty() {
        text.push(Line::from(""));
        text.push(Line::from(
            "Left as they are, because they're no longer the files the install added:",
        ));
        for r in &u.survey.replaced {
            text.push(Line::from(format!("  {}", short_path(p, r))));
        }
    }
    if !u.survey.shared_with.is_empty() {
        text.push(Line::from(""));
        let n = u.survey.shared_with.len();
        text.push(Line::from(if n == 1 {
            "1 other game uses the same prefix, so the prefix's files stay for now. Once it's uninstalled, uninstall this game again to remove them.".to_string()
        } else {
            format!("{n} other games use the same prefix, so the prefix's files stay for now. Once they're all uninstalled, uninstall this game again to remove them.")
        }));
    }
    text.push(Line::from(""));
    let focus = p.focused();
    let tick = |on: bool| if on { "[x]" } else { "[ ]" };
    let mut toggle = |b: Button, on: bool, label: String| {
        let sel = focus == Some(Item::Button(b));
        text.push(
            Line::from(vec![
                gutter(sel),
                Span::raw(format!("{} {label}", tick(on))),
            ])
            .style(if sel {
                Style::new().bg(theme::SELECT_BG)
            } else {
                Style::new()
            }),
        );
    };
    if !u.survey.settings.is_empty() {
        let titles: Vec<&str> = u.survey.settings.iter().map(|s| s.title.as_str()).collect();
        toggle(
            Button::KeepSettings,
            u.put_back_settings,
            format!("Put back the game's settings: {}", titles.join(", ")),
        );
    }
    if !u.survey.launcher_lines().is_empty() {
        toggle(
            Button::KeepOverride,
            u.keep_override,
            "Keep the DLL override in the launcher".into(),
        );
    }
    if let Some(t) = &u.survey.sound_log {
        toggle(
            Button::SoundLogOff,
            u.turn_off_sound_log,
            format!("Turn off sound logging in {}", t.launcher.label()),
        );
    }
    if u.survey.vcrun_present {
        toggle(
            Button::RemoveVcrun,
            u.remove_vcrun,
            "Remove Microsoft's VC++ 2022 runtime from the prefix".into(),
        );
    }
    text
}

const SPINNER: [&str; 4] = ["|", "/", "-", "\\"];

/// Each step with a tick (the running one with a spinner) and what it did
/// under it. Once it's over the details fold away and the finish follows:
/// what happened, the numbered next steps, the settings changed, and every
/// warning from the run.
fn run_lines(r: &crate::panel::run::RunView, width: usize) -> Vec<Line<'static>> {
    let mut text: Vec<Line<'static>> = Vec::new();
    let done = r.finished();
    for (i, (s, details)) in r.steps.iter().enumerate() {
        let last = i + 1 == r.steps.len();
        let mark = if last && !done {
            let tick = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() / 150) as usize;
            Span::styled(format!(" {} ", SPINNER[tick % 4]), theme::key())
        } else if r.warned.contains(&i) {
            Span::styled(" ! ", theme::label())
        } else {
            Span::styled(" ✓ ", theme::green())
        };
        text.push(Line::from(vec![mark, Span::raw(s.clone())]));
        if !done {
            for d in details {
                text.push(Line::from(Span::styled(format!("     {d}"), theme::dim())));
            }
        }
    }
    if !done {
        for n in &r.notes {
            text.push(Line::from(vec![
                Span::styled(" ! ", theme::label()),
                Span::raw(n.clone()),
            ]));
        }
        return text;
    }
    let Some(fin) = &r.result else { return text };
    let heading = |text: &mut Vec<Line<'static>>, h: String, style: Style| {
        text.push(Line::from(""));
        text.push(Line::from(Span::styled(format!(" {h}"), style)));
    };
    if !fin.lines.is_empty() {
        text.push(Line::from(""));
        let style = if fin.ok {
            theme::white()
        } else {
            theme::label()
        };
        for l in &fin.lines {
            for part in wrap(l, width.saturating_sub(2)) {
                text.push(Line::from(Span::styled(format!(" {part}"), style)));
            }
        }
    }
    if !fin.next.is_empty() {
        heading(&mut text, "Next steps".into(), theme::note());
        for (n, step) in fin.next.iter().enumerate() {
            for (i, part) in wrap(step, width.saturating_sub(5)).into_iter().enumerate() {
                text.push(if i == 0 {
                    Line::from(vec![
                        Span::styled(format!("  {}. ", n + 1), theme::key()),
                        Span::raw(part),
                    ])
                } else {
                    Line::from(format!("     {part}"))
                });
            }
        }
    }
    if !fin.settings.is_empty() {
        heading(&mut text, "Game settings changed".into(), theme::note());
        for (title, follow) in &fin.settings {
            text.push(Line::from(vec![
                Span::styled("  • ", theme::green()),
                Span::raw(title.clone()),
            ]));
            for part in wrap(follow, width.saturating_sub(4)) {
                text.push(Line::from(Span::styled(
                    format!("    {part}"),
                    theme::dim(),
                )));
            }
        }
    }
    if !r.notes.is_empty() {
        let n = r.notes.len();
        let h = if n == 1 {
            "1 warning".to_string()
        } else {
            format!("{n} warnings")
        };
        heading(&mut text, h, theme::label());
        for note in &r.notes {
            for (i, part) in wrap(note, width.saturating_sub(4)).into_iter().enumerate() {
                let lead = if i == 0 { "  ! " } else { "    " };
                text.push(Line::from(vec![
                    Span::styled(lead, theme::label()),
                    Span::raw(part),
                ]));
            }
        }
    }
    if let Some(log) = &fin.log {
        heading(&mut text, "Log saved".into(), theme::note());
        for part in wrap(log, width.saturating_sub(2)) {
            text.push(Line::from(format!("  {part}")));
        }
        if !fin.ok {
            text.push(Line::from(""));
            text.push(Line::from(Span::styled(
                "  Something wrong? Attach this log to a bug report:",
                theme::white(),
            )));
            text.push(Line::from(Span::styled(
                format!("  {}", crate::runlog::BUG_REPORT_PAGE),
                theme::key(),
            )));
        }
    }
    text
}

pub fn button_label(p: &Panel, b: Button) -> &'static str {
    match b {
        Button::Install => "Install",
        Button::Apply => "Apply changes",
        Button::Uninstall => "Uninstall…",
        Button::SoundLog if p.sound_log_on => "Turn the sound log off",
        Button::SoundLog => "Turn the sound log on",
        Button::CheckAgain => "Check again",
        Button::Confirm => match &p.screen {
            Screen::Uninstall(_) => "Uninstall",
            _ => "Apply",
        },
        Button::Back => match &p.screen {
            Screen::Run(_) => "Back to the game",
            _ => "Cancel",
        },
        Button::KeepSettings | Button::KeepOverride | Button::SoundLogOff | Button::RemoveVcrun => {
            ""
        }
    }
}

fn draw_buttons(f: &mut Frame, p: &Panel, area: Rect) {
    if p.running() {
        return;
    }
    let focus = p.focused();
    let mut spans = Vec::new();
    for b in p.buttons() {
        if matches!(&p.screen, Screen::Confirm { jobs, .. } if jobs.is_empty())
            && b == Button::Confirm
        {
            continue;
        }
        let sel = focus == Some(Item::Button(b));
        let style = if sel {
            Style::new()
                .fg(theme::SELECT_TEXT)
                .bg(theme::SELECT_BAR)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme::LABEL)
        };
        spans.push(Span::styled(format!("[ {} ]", button_label(p, b)), style));
        spans.push(Span::raw("  "));
    }
    f.render_widget(Paragraph::new(Line::from(spans)).centered(), area);
}

fn help_text(p: &Panel) -> String {
    if p.running() {
        return "Working. This can take a minute while files download.".into();
    }
    match p.focused() {
        Some(Item::Choice(si, ri)) => {
            let r = p.choice(si, ri);
            r.options[r.chosen].help.clone()
        }
        Some(Item::Setting(i)) => {
            let fix = &p.fixes[i];
            if fix.follow_up.is_empty() {
                fix.reason.clone()
            } else {
                format!("{} {}", fix.reason, fix.follow_up)
            }
        }
        Some(Item::Button(b)) => match b {
            Button::Install => "Shows what will be installed before anything is changed.".into(),
            Button::Apply => "Shows what will change before anything is changed.".into(),
            Button::Uninstall => "Shows what uninstalling removes and puts back.".into(),
            Button::SoundLog if p.sound_log_on => "Stops writing openal.log the next time the game runs.".into(),
            Button::SoundLog => "Writes openal.log in the game's folder the next time it runs, for working out a sound problem.".into(),
            Button::CheckAgain => "Looks at the game's folder and prefix again.".into(),
            _ => String::new(),
        },
        None => String::new(),
    }
}

/// The page's keys, for the browser's key bar.
pub fn keys(p: &Panel) -> Vec<(&'static str, &'static str)> {
    if matches!(&p.question, Some(q) if matches!(q.kind, crate::panel::Ask::Waiting)) {
        vec![("Enter/s/Esc", "skip")]
    } else if p.question.is_some() {
        QUESTION_KEYS.to_vec()
    } else if p.list.is_some() {
        vec![("↑/↓", "move"), ("Enter", "pick"), ("Esc", "keep")]
    } else if p.running() {
        Vec::new()
    } else if matches!(p.screen, Screen::Run(_)) {
        vec![("Enter", "back to the game")]
    } else if matches!(p.screen, Screen::Confirm { .. }) {
        vec![("←/→", "move"), ("Enter", "press"), ("Esc", "cancel")]
    } else if matches!(p.screen, Screen::Uninstall(_)) {
        vec![
            ("↑/↓", "move"),
            ("Space", "tick"),
            ("Enter", "press"),
            ("Esc", "cancel"),
        ]
    } else {
        vec![
            ("↑/↓", "move"),
            ("Tab", "next section"),
            ("Enter", "choose"),
            ("Space", "tick"),
            ("Esc", "back"),
            ("F1", "help"),
        ]
    }
}

fn popup(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

/// Every setting's pop-up is this wide, whatever its text, so they all look
/// alike; long descriptions wrap instead of widening the box.
pub const LIST_W: u16 = 60;

fn draw_list(f: &mut Frame, p: &Panel, area: Rect) {
    let (Some(sel), Some(item)) = (p.list, p.focused()) else {
        return;
    };
    let row = match item {
        Item::Choice(si, ri) => p.choice(si, ri),
        _ => return,
    };
    draw_dropdown(
        f,
        row.title,
        &row.options,
        (row.chosen, sel),
        area,
        &p.list_top,
    );
}

/// Rows kept between the highlighted option and the edge of a scrolling list.
const LIST_SCROLL_OFF: usize = 2;

/// The first line of a list's window: where it was (`top`), moved only as far
/// as it takes to show all of the highlighted option's lines (`first` to
/// `last`) with a little room either side, within the list's `total` lines.
pub fn list_window(top: usize, first: usize, last: usize, viewport: usize, total: usize) -> usize {
    if total <= viewport {
        return 0;
    }
    let room = LIST_SCROLL_OFF.min(viewport.saturating_sub(last - first + 1) / 2);
    let mut top = top.min(total - viewport);
    if first < top + room {
        top = first.saturating_sub(room);
    }
    if last + room >= top + viewport {
        top = (last + room + 1).saturating_sub(viewport);
    }
    top.min(total - viewport)
}

/// A list of options in a pop-up `LIST_W` wide, under `field` like a
/// dropdown (above it when there's no room below), or in the middle of `area`
/// when there's no field on screen.
pub fn draw_dropdown(
    f: &mut Frame,
    title: &str,
    options: &[crate::panel::Opt],
    (chosen, sel): (usize, usize),
    area: Rect,
    top: &std::cell::Cell<usize>,
) {
    let w = LIST_W.min(area.width);
    // Inside the border and the margin, after the gutter and the mark.
    let text_w = usize::from(w.saturating_sub(2 + 4))
        .saturating_sub(4)
        .max(1);
    let (lines, spans) = list_lines_and_spans(options, chosen, sel, text_w);
    // As tall as its lines, or the screen; a longer list scrolls.
    let h = (lines.len() as u16 + 4).min(area.height);
    // Always in the middle of the screen, wherever its field is.
    let r = popup(area, w, h);
    let viewport = usize::from(r.height.saturating_sub(4)).max(1);
    let total = lines.len();
    let (first, last) = spans.get(sel).copied().unwrap_or((0, 0));
    let at = list_window(top.get(), first, last, viewport, total);
    top.set(at);
    crate::ui::open_popup(f, r);
    f.render_widget(
        Paragraph::new(lines)
            .scroll((u16::try_from(at).unwrap_or(u16::MAX), 0))
            .block(crate::ui::popup_box(title).padding(crate::ui::MARGIN)),
        r,
    );
    crate::ui::scroll_bar(f, r, viewport, total, at);
}

/// [`list_lines`], and each option's first and last line among them.
pub fn list_lines_and_spans(
    options: &[crate::panel::Opt],
    chosen: usize,
    sel: usize,
    text_w: usize,
) -> (Vec<Line<'static>>, Vec<(usize, usize)>) {
    let mut lines = Vec::new();
    let mut spans = Vec::new();
    for (i, o) in options.iter().enumerate() {
        if i > 0 {
            lines.push(Line::from(""));
        }
        let one = option_lines(o, i == chosen, i == sel, text_w);
        spans.push((lines.len(), lines.len() + one.len().max(1) - 1));
        lines.extend(one);
    }
    (lines, spans)
}

/// A setting's options for its pop-up: each label with its description
/// wrapped under it, a blank row between options, the highlighted one on a
/// dark background.
pub fn list_lines(
    options: &[crate::panel::Opt],
    chosen: usize,
    sel: usize,
    text_w: usize,
) -> Vec<Line<'static>> {
    list_lines_and_spans(options, chosen, sel, text_w).0
}

/// One option: its label (marked when it's the one chosen), then its
/// description, wrapped at `text_w`.
fn option_lines(
    o: &crate::panel::Opt,
    chosen: bool,
    on: bool,
    text_w: usize,
) -> Vec<Line<'static>> {
    let bg = if on {
        Style::new().bg(theme::SELECT_BG)
    } else {
        Style::new()
    };
    let mark = if chosen { "• " } else { "  " };
    let mut lines = Vec::new();
    for (j, l) in wrap(&o.label, text_w).into_iter().enumerate() {
        lines.push(
            Line::from(vec![
                gutter(on),
                Span::raw(if j == 0 { mark } else { "  " }),
                Span::styled(l, theme::white()),
            ])
            .style(bg),
        );
    }
    if !o.help.is_empty() {
        for l in wrap(&o.help, text_w) {
            lines.push(
                Line::from(vec![
                    gutter(on),
                    Span::raw("  "),
                    Span::styled(l, theme::dim()),
                ])
                .style(bg),
            );
        }
    }
    lines
}

/// A yes/no question in a pop-up, with Yes and No buttons; `yes` is the
/// highlighted one.
pub(crate) fn draw_question(f: &mut Frame, text: &str, ask: &str, yes: bool, area: Rect) {
    draw_popup(f, text, ask, &[("Yes", yes), ("No", !yes)], None, area);
}

/// `draw_question` with any buttons (the highlighted one marked), and a dim
/// line under them.
fn draw_popup(
    f: &mut Frame,
    text: &str,
    ask: &str,
    buttons: &[(&str, bool)],
    footer: Option<&str>,
    area: Rect,
) {
    let w = (text.chars().count().max(ask.chars().count()) + 6).min(70) as u16;
    let button = |label: &str, sel: bool| {
        let style = if sel {
            Style::new()
                .fg(theme::SELECT_TEXT)
                .bg(theme::SELECT_BAR)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme::LABEL)
        };
        Span::styled(format!("[ {label} ]"), style)
    };
    let mut row = Vec::new();
    for (label, sel) in buttons {
        if !row.is_empty() {
            row.push(Span::raw("  "));
        }
        row.push(button(label, *sel));
    }
    let mut lines = vec![
        Line::from(text.to_string()),
        Line::from(""),
        Line::from(Span::styled(ask.to_string(), theme::white())),
        Line::from(""),
        Line::from(row).centered(),
    ];
    if let Some(footer) = footer {
        lines.push(Line::from(Span::styled(footer.to_string(), theme::dim())).centered());
    }
    let inner_w = usize::from(w.saturating_sub(4)).max(1);
    let rows: usize = [text, "", ask, "", ""]
        .iter()
        .map(|l| l.chars().count().div_ceil(inner_w).max(1))
        .sum();
    let rows = rows + usize::from(footer.is_some());
    let r = popup(area, w, rows as u16 + 2);
    crate::ui::open_popup(f, r);
    f.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: true }).block(
            plain()
                .border_style(theme::key())
                .padding(ratatui::widgets::Padding::horizontal(1)),
        ),
        r,
    );
}

/// [`eax_restore::panel::question_key`] for the terminal's own key codes.
pub(crate) fn question_key(code: KeyCode, yes: &mut bool) -> Option<bool> {
    eax_restore::panel::question_key(crate::keys::code(code), yes)
}

/// The key bar while a yes/no question shows.
pub(crate) const QUESTION_KEYS: [(&str, &str); 4] = [
    ("←/→", "move"),
    ("Enter", "press"),
    ("y", "yes"),
    ("n", "no"),
];

/// A path inside the game's folder or its prefix, from there.
fn short_path(p: &Panel, path: &std::path::Path) -> String {
    if let Ok(rest) = path.strip_prefix(&p.facts.game_dir) {
        return format!("game folder/{}", rest.display());
    }
    if let Some(rest) = p
        .facts
        .prefix
        .as_deref()
        .and_then(|x| path.strip_prefix(x).ok())
    {
        return format!("prefix/{}", rest.display());
    }
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::run::{Finish, RunView};

    #[test]
    fn a_list_window_moves_only_as_far_as_the_highlight_needs() {
        // 100 lines, 20 showing, two rows of room kept either side.
        assert_eq!(list_window(0, 0, 1, 20, 100), 0);
        // Within the window: it stays.
        assert_eq!(list_window(0, 10, 11, 20, 100), 0);
        // Near the bottom edge: just enough to show it with its room.
        assert_eq!(list_window(0, 18, 19, 20, 100), 2);
        // Back up near the top: the window follows.
        assert_eq!(list_window(30, 30, 31, 20, 100), 28);
        // The end of the list, and a list that fits.
        assert_eq!(list_window(0, 98, 99, 20, 100), 80);
        assert_eq!(list_window(5, 3, 4, 20, 10), 0);
    }

    fn text(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn a_step_that_raised_a_warning_is_not_ticked() {
        let steps = ["Writing alsoft.ini", "Setting the DLL override in Heroic"];
        let mut r = crate::panel::run::RunView::finished_with(
            steps.map(|s| (s.to_string(), Vec::new())).to_vec(),
            vec!["Heroic stayed open.".into()],
            Default::default(),
        );
        r.warned.insert(1);
        let lines: Vec<String> = run_lines(&r, 80)
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect();
        assert_eq!(lines[0], " ✓ Writing alsoft.ini");
        assert_eq!(lines[1], " ! Setting the DLL override in Heroic");
    }

    #[test]
    fn the_finish_folds_the_details_and_lists_next_steps_settings_and_warnings() {
        let r = RunView::finished_with(
            vec![(
                "Copying the files into the game's folder".into(),
                vec!["Copied dsound.dll to the game folder".into()],
            )],
            vec!["Couldn't write /x/dsound.dll.".into()],
            Finish {
                ok: true,
                title: "Installed".into(),
                next: vec![
                    "Launch Thief Gold. The DLL override is in Steam's launch options, so just hit Play.".into(),
                ],
                settings: vec![(
                    "Enable Pro Logic surround sound".into(),
                    "Don't forget to set your AV receiver or Soundbar to Dolby Pro Logic.".into(),
                )],
                lines: Vec::new(),
                log: None,
            },
        );
        let t = text(&run_lines(&r, 60)).join("\n");
        assert!(t.contains(" ✓ Copying the files into the game's folder"));
        assert!(!t.contains("Copied dsound.dll to the game folder"), "{t}");
        let order = [
            " Next steps",
            "  1. Launch Thief Gold.",
            " Game settings changed",
            "  • Enable Pro Logic surround sound",
            "    Don't forget to set your AV receiver",
            " 1 warning",
            "  ! Couldn't write /x/dsound.dll.",
        ];
        let at: Vec<usize> = order
            .iter()
            .map(|s| t.find(s).unwrap_or_else(|| panic!("{s:?} in\n{t}")))
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{t}");
    }
}

/// The page as drawn, for panels in the states the shared crate sets up.
#[cfg(test)]
mod page_tests {
    use super::*;
    use crate::engine::game_settings::Status;
    use crate::engine::speakers::{Layout, Speakers};
    use crate::panel::testing::*;
    use crate::panel::*;
    // Named here: the drawing code above imports the terminal's own key types.
    use crate::engine::builds::Build;
    use crate::panel::KeyCode;
    use crate::theme;

    fn screen(p: &Panel, w: u16, h: u16) -> Vec<String> {
        use ratatui::backend::TestBackend;
        let mut t = ratatui::Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, p, f.area())).unwrap();
        let buf = t.backend().buffer().clone();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    fn col_of(row: &str, s: &str) -> usize {
        row[..row.find(s).unwrap()].chars().count()
    }

    /// The open pop-up's rows, from its top border to its bottom one, cut to
    /// its own columns.
    fn open_list(p: &Panel, title: &str) -> Vec<String> {
        let rows = screen(p, 160, 50);
        let top = rows
            .iter()
            .position(|r| {
                r.contains(&format!("╭─ {title} ")) || r.contains(&format!("─ {title} ─"))
            })
            .unwrap_or_else(|| panic!("{}", rows.join("\n")));
        // The list's own corner: the last one before its title, since a
        // full-height list shares its top row with the page's border.
        let chars: Vec<char> = rows[top].chars().collect();
        let at = chars
            .iter()
            .collect::<String>()
            .find(&format!(" {title} "))
            .map(|b| rows[top][..b].chars().count())
            .unwrap();
        let left = chars[..at].iter().rposition(|&c| c == '╭').unwrap();
        let width = chars[left..].iter().position(|&c| c == '╮').unwrap() + 1;
        rows[top..]
            .iter()
            .map(|r| r.chars().skip(left).take(width).collect::<String>())
            .take_while(|r| !r.starts_with('╰'))
            .collect()
    }

    fn row_of(rows: &[String], s: &str) -> usize {
        rows.iter().position(|r| r.contains(s)).unwrap()
    }

    #[test]
    fn a_fresh_game_installs_with_the_choices_made() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        // Before the game's first run Proton hasn't made its prefix.
        let pfx = home.join(".local/share/Steam/steamapps/compatdata/424242/pfx");
        let away = pfx.with_extension("away");
        std::fs::rename(&pfx, &away).unwrap();
        let p = Panel::open("Test Game", &game, None, &home);
        assert!(p.problem.is_some());
        assert_eq!(p.gate, Some(Gate::NoPrefix));
        assert_eq!(p.buttons(), [Button::CheckAgain]);
        // Once it has, it's found in compatdata, with no protontricks needed.
        std::fs::rename(&away, &pfx).unwrap();
        let mut p = Panel::open("Test Game", &game, None, &home);
        assert_eq!(p.facts.prefix.as_deref(), Some(pfx.as_path()));
        p.build();
        assert!(p.problem.is_none(), "{:?}", p.problem);
        assert_eq!(p.gate, None);
        assert_eq!(p.buttons(), [Button::Install]);
        let default = p.facts.default_plan();
        assert_eq!(p.plan().speakers, default.speakers);
        assert!(!p.dirty());

        pick(&mut p, RowKind::Speakers, 6);
        pick(&mut p, RowKind::Arch, 1);
        let plan = p.plan();
        assert_eq!(plan.speakers, Speakers::surround(Layout::Surround51));
        assert_eq!(plan.arch, 64);
        assert!(p.dirty());

        // Leaving with choices made asks first, with Yes and No buttons;
        // "no" stays.
        p.handle_key(key(KeyCode::Esc));
        assert!(p.question.is_some());
        let rows = screen(&p, 160, 50);
        assert!(
            rows.iter().any(|r| r.contains("[ Yes ]  [ No ]")),
            "{}",
            rows.join("\n")
        );
        p.handle_key(key(KeyCode::Char('n')));
        assert!(!p.closed);
        // The arrows move to No, and Enter presses it.
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Right));
        assert!(p.question.as_ref().is_some_and(|q| !q.yes));
        p.handle_key(key(KeyCode::Enter));
        assert!(p.question.is_none() && !p.closed);
        // Enter on Yes, highlighted to start with, leaves.
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Enter));
        assert!(p.closed);
        // y still answers straight away.
        p.closed = false;
        p.handle_key(key(KeyCode::Esc));
        p.handle_key(key(KeyCode::Char('y')));
        assert!(p.closed);
    }

    #[test]
    fn the_close_question_answers_yes_by_itself_unless_a_key_stops_it() {
        let (_tmp, mut p, tx, answers) = running_page();
        let ask = || run::Msg::Question("Steam is running.".into(), "Close it?".into(), true);
        tx.send(ask()).unwrap();
        p.tick();
        let shown = screen(&p, 160, 50);
        assert!(shown.iter().any(|r| r.contains("Yes in 25s")), "{shown:#?}");
        p.question.as_mut().unwrap().kind = Ask::Countdown(std::time::Instant::now());
        p.tick();
        assert!(p.question.is_none());
        assert_eq!(answers.try_recv(), Ok(run::Answer::TimedOut));
        // Moving between the buttons stops the countdown.
        tx.send(ask()).unwrap();
        p.tick();
        p.handle_key(key(KeyCode::Right));
        assert!(matches!(p.question.as_ref().unwrap().kind, Ask::YesNo));
        p.handle_key(key(KeyCode::Enter));
        assert_eq!(answers.try_recv(), Ok(run::Answer::No));
        // A question with no countdown shows none.
        tx.send(run::Msg::Question(
            "No checksum.".into(),
            "Install?".into(),
            false,
        ))
        .unwrap();
        p.tick();
        assert!(!screen(&p, 160, 50).iter().any(|r| r.contains("Yes in")));
    }

    #[test]
    fn the_wait_pop_up_offers_only_skip_and_goes_once_the_launcher_closes() {
        let (_tmp, mut p, tx, answers) = running_page();
        let waiting = || run::Msg::Waiting("A game is running.".into(), "Close Heroic.".into());
        tx.send(waiting()).unwrap();
        p.tick();
        let shown = screen(&p, 160, 50);
        assert!(shown.iter().any(|r| r.contains("[ Skip ]")), "{shown:#?}");
        assert!(!shown.iter().any(|r| r.contains("[ Yes ]")));
        // y and n are no answer to it.
        p.handle_key(key(KeyCode::Char('y')));
        p.handle_key(key(KeyCode::Char('n')));
        assert!(p.question.is_some() && answers.try_recv().is_err());
        tx.send(run::Msg::WaitOver).unwrap();
        p.tick();
        assert!(p.question.is_none() && answers.try_recv().is_err());
        for code in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char('s')] {
            tx.send(waiting()).unwrap();
            p.tick();
            p.handle_key(key(code));
            assert!(p.question.is_none());
            assert_eq!(answers.try_recv(), Ok(run::Answer::No));
        }
    }

    #[test]
    fn an_installed_game_names_its_builds_and_keeps_them() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        touch(&game.join("dsound.dll"), "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\n# DSOAL: r690\n# OpenAL Soft: 1.24.3\n{g}/dsound.dll\n",
                crate::engine::manifest::HEADER,
                g = game.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        let banner: String = banner_lines(&p)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(banner, " ● DSOAL r690 and OpenAL Soft 1.24.3 are installed");
        let keep = p.row(RowKind::DsoalBuild).unwrap();
        assert_eq!(keep.value(), "Keep the installed one");
        assert_eq!(
            keep.options[0].help,
            "Keeps DSOAL r690, which is in the game now."
        );
        // A reinstall for another reason puts the same versions back.
        pick(&mut p, RowKind::Arch, 1);
        let plan = p.plan();
        assert_eq!(plan.dsoal_build, Build::Exact("r690".into()));
        assert_eq!(plan.openal_build, Build::Exact("1.24.3".into()));
    }

    #[test]
    fn a_game_with_only_its_kept_override_left_is_partly_uninstalled() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let game = steam_game(&home);
        let vdf = home.join("localconfig.vdf");
        touch(&vdf, "x");
        touch(
            &game.join(crate::engine::manifest::FILE_NAME),
            &format!(
                "{}\nLAUNCHER:steam\t{}\t424242\t__ABSENT__\tWINEDLLOVERRIDES=\"dsound=n,b\" %command%\n",
                crate::engine::manifest::HEADER,
                vdf.display()
            ),
        );
        let mut p = Panel::open("Test Game", &game, None, &home);
        p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
        p.build();
        // DSOAL and OpenAL Soft are gone, so it isn't shown as installed...
        assert!(p.installed.is_none());
        assert!(p.kept.is_some());
        // ...but Uninstall is still there to take the override out.
        assert_eq!(p.buttons(), vec![Button::Install, Button::Uninstall]);
        let banner: String = banner_lines(&p).iter().map(|l| l.to_string()).collect();
        assert!(
            banner.contains(
                "Partly uninstalled, as the DLL override in Steam's launch options is still there"
            ),
            "{banner}"
        );
    }

    #[test]
    fn every_choice_shows_in_full_at_the_pop_ups_fixed_width() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.facts.wants_cpu_limit = true;
        p.build();
        let inner = usize::from(LEFT_W - 2);
        let (_, field_w) = field_geometry(&p, inner);
        for r in p.rows() {
            for o in &r.options {
                assert!(
                    o.label.chars().count() <= field_w,
                    "\"{}\" in {} is cut at {field_w} columns",
                    o.label,
                    r.title
                );
            }
        }
        // The widest title column any game can have ("Profile's sound
        // values", shown only with a profile) still leaves room for them.
        let longest = p
            .rows()
            .flat_map(|r| r.options.iter().map(|o| o.label.chars().count()))
            .max()
            .unwrap();
        let widest_title = "Profile's sound values".chars().count() + 2;
        assert!(inner >= 2 + 2 + widest_title + 6 + 11 + longest);
    }

    #[test]
    fn the_boxes_follow_the_scripts_steps() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let titles: Vec<&str> = p.sections.iter().map(|s| s.title).collect();
        assert_eq!(
            titles,
            [
                "Audio engine",
                "Runtimes",
                "Speakers",
                "Compatibility tweaks",
                "DLL override"
            ]
        );
        // One column (a narrow window), so the boxes read top to bottom.
        let rows = screen(&p, 100, 60);
        let order: Vec<usize> = [
            "1. Audio engine",
            "2. Runtimes",
            "3. Speakers",
            "4. Compatibility tweaks",
            "5. DLL override",
            "6. Game settings",
        ]
        .iter()
        .map(|t| row_of(&rows, t))
        .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{}", rows.join("\n"));
    }

    #[test]
    fn a_pop_up_on_a_narrow_window_with_only_the_checks_that_need_a_look() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));

        let rows = screen(&p, 100, 50);
        let title = row_of(&rows, "Test Game ─ Steam");
        let left = (100 - usize::from(LEFT_W)) / 2;
        let corner: Vec<char> = rows[title].chars().collect();
        assert_eq!(corner[left], '╭', "{}", rows.join("\n"));
        assert_eq!(corner[left + usize::from(LEFT_W) - 1], '╮');
        assert!(!rows.iter().any(|r| r.contains("Console")));
        assert!(rows.iter().any(|r| r.contains("[ Install ]")));
        // Every check came out fine, so the Status box has only its one line.
        assert!(!rows.iter().any(|r| r.contains("[ OK ]")));
        assert!(!rows
            .iter()
            .any(|r| r.contains("[WARN]") || r.contains("[FAIL]")));

        // A problem shows in the Status box, above the choices.
        p.facts.store = None;
        p.build();
        let rows = screen(&p, 160, 50);
        let warn = row_of(&rows, "[WARN] Store");
        assert!(
            warn < row_of(&rows, "1. Audio engine"),
            "{}",
            rows.join("\n")
        );
        assert!(!rows.iter().any(|r| r.contains("[ OK ]")));
    }

    #[test]
    fn detected_values_say_so_until_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        // The test game's .exe is 32-bit, so the architecture was detected;
        // the builds are a default.
        assert!(p.row(RowKind::Arch).unwrap().shows_detected());
        assert!(!p.row(RowKind::DsoalBuild).unwrap().shows_detected());
        assert!(!p.row(RowKind::OpenalBuild).unwrap().shows_detected());
        let rows = screen(&p, 160, 50);
        let arch = &rows[row_of(&rows, "Architecture")];
        assert!(
            arch.contains("[ 32-bit") && arch.contains("▾ ] (detected)"),
            "{arch}"
        );
        assert!(!rows[row_of(&rows, "DSOAL build")].contains("(detected)"));

        // Where the override goes is the page's choice, never "detected".
        assert!(!p.row(RowKind::Override).unwrap().shows_detected());
        assert!(!rows[row_of(&rows, "DLL override  ")].contains("(detected)"));

        pick(&mut p, RowKind::Arch, 1);
        let rows = screen(&p, 160, 50);
        assert!(!rows[row_of(&rows, "Architecture")].contains("(detected)"));
        pick(&mut p, RowKind::Arch, 0);
        assert!(p.row(RowKind::Arch).unwrap().shows_detected());
    }

    #[test]
    fn the_page_uses_the_lists_colours() {
        use ratatui::backend::TestBackend;
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let mut t = ratatui::Terminal::new(TestBackend::new(160, 50)).unwrap();
        t.draw(|f| draw(f, &p, f.area())).unwrap();
        let buf = t.backend().buffer().clone();
        let rows = screen(&p, 160, 50);
        let cell = |row: usize, s: &str| {
            let x = col_of(&rows[row], s) as u16;
            buf[(x, row as u16)].clone()
        };
        // The focused first row: list selection colours.
        let engine = row_of(&rows, "Audio engine  ");
        let c = cell(engine, "Audio engine  ");
        assert_eq!(c.fg, theme::SELECT_TEXT);
        assert_eq!(c.bg, theme::SELECT_BG);
        // Another row's name: the filters' colour; a detected value: green.
        let arch = row_of(&rows, "Architecture");
        assert_eq!(cell(arch, "Architecture").fg, theme::FILTER_LABEL);
        assert_eq!(cell(arch, "32-bit").fg, ratatui::style::Color::Green);
    }

    #[test]
    fn settings_read_like_the_settings_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let many = [
            "com_videoRam",
            "r_renderer",
            "r_shadows",
            "image_anisotropy",
        ];
        p.fixes = vec![
            fix("Fix low image quality", Status::Offer, &many),
            fix("Fix blurry text", Status::Offer, &["gui_smallFontLimit"]),
            fix("Fix low-res textures", Status::Missing, &[]),
        ];
        let rows = screen(&p, 160, 60);
        // Each title with its tag at the right; an unfocused big setting says
        // how many keys, a small one lists them.
        let big = row_of(&rows, "Fix low image quality");
        assert!(rows[big].contains("(verified)"));
        assert!(
            rows[big + 1].contains("4 changes in autoexec.cfg"),
            "{}",
            rows.join("\n")
        );
        let small = row_of(&rows, "Fix blurry text");
        assert!(rows[small + 1].contains("autoexec.cfg"));
        assert!(rows[small + 2].contains("gui_smallFontLimit  (not set) → 1"));
        let waits = row_of(&rows, "Fix low-res textures");
        assert!(rows[waits + 1].contains("Needs Quake4Config.cfg, which Test Game creates"));

        // Focused, the big one lists every key, the arrows in one column.
        p.focus = p
            .items()
            .iter()
            .position(|i| *i == Item::Setting(0))
            .unwrap();
        let rows = screen(&p, 160, 60);
        let big = row_of(&rows, "Fix low image quality");
        let arrows: Vec<usize> = (0..many.len())
            .map(|k| col_of(&rows[big + 2 + k], "→"))
            .collect();
        assert!(rows[big + 2].contains("com_videoRam"));
        assert!(
            arrows.windows(2).all(|w| w[0] == w[1]),
            "{}",
            rows.join("\n")
        );
    }

    #[test]
    fn the_banner_says_whether_its_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let text = |p: &Panel| -> Vec<String> {
            banner_lines(p)
                .iter()
                .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
                .collect()
        };
        assert_eq!(text(&p), [" ● Not installed"]);
        p.facts.prefix = None;
        p.build();
        assert_eq!(
            text(&p)[0],
            " ● Can't install yet, because Test Game has no Wine prefix"
        );
        // The Status card is the left column's first box; no Game profile.
        let rows = screen(&p, 160, 50);
        let status = row_of(&rows, " Status ");
        assert_eq!(
            status,
            row_of(&rows, "Test Game ─ Steam") + 1,
            "{}",
            rows.join("\n")
        );
        assert!(!rows.iter().any(|r| r.contains("Game profile")));
        assert!(!rows.iter().any(|r| r.contains("ompatib")));
    }

    #[test]
    fn choices_are_dropdowns_that_open_in_the_middle() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let rows = screen(&p, 160, 50);
        let chevrons: Vec<usize> = [
            "Audio engine  ",
            "DSOAL build",
            "OpenAL Soft build",
            "Architecture",
            "COM routing",
        ]
        .iter()
        .map(|name| {
            let r = &rows[row_of(&rows, name)];
            assert!(r.contains("[ "), "{r}");
            col_of(r, "▾")
        })
        .collect();
        assert!(
            chevrons.windows(2).all(|w| w[0] == w[1]),
            "{}",
            rows.join("\n")
        );

        // Enter on a build: its list opens in the middle of the screen,
        // not under the field.
        pick_focus(&mut p, RowKind::OpenalBuild);
        p.handle_key(key(KeyCode::Enter));
        let rows = screen(&p, 160, 50);
        let top = row_of(&rows, " OpenAL Soft build ─");
        let list = open_list(&p, "OpenAL Soft build");
        let height = list.len() + 1;
        assert_eq!(top, (50 - height) / 2, "{}", rows.join("\n"));
        let title = rows[top].find(" OpenAL Soft build ").unwrap();
        let left = rows[top][..title]
            .rfind('╭')
            .map(|b| rows[top][..b].chars().count());
        assert_eq!(
            left,
            Some((160 - usize::from(LIST_W)) / 2),
            "{}",
            rows.join("\n")
        );
    }

    #[test]
    fn a_long_list_scrolls_to_keep_the_highlight_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let revs: Vec<String> = (660..=697).rev().map(|n| format!("r{n}")).collect();
        p.set_build_info(crate::build_choice::BuildInfo {
            catalog: crate::engine::builds::Catalog {
                dsoal: revs
                    .iter()
                    .map(|r| crate::engine::builds::Release {
                        tag: r.clone(),
                        date: "2026-01-01".into(),
                    })
                    .collect(),
                openal: Vec::new(),
            },
            ..crate::build_choice::BuildInfo::default()
        });
        pick_focus(&mut p, RowKind::DsoalBuild);
        p.handle_key(key(KeyCode::Enter));
        let list = open_list(&p, "DSOAL build");
        let rows = screen(&p, 160, 50);
        // No taller than the screen, with a scroll bar inside its right edge.
        assert!(list.len() < 50, "{}", rows.join("\n"));
        assert!(list.iter().any(|r| r.contains("Latest")));
        assert!(
            list.iter().any(|r| r.ends_with("││")),
            "{}",
            list.join("\n")
        );

        // End: the last build in full, the first options scrolled away.
        p.handle_key(key(KeyCode::End));
        let list = open_list(&p, "DSOAL build");
        // The last build in full: its name, then when it came out.
        let at = list
            .iter()
            .position(|r| r.contains("DSOAL r660"))
            .unwrap_or_else(|| panic!("{}", list.join("\n")));
        assert!(
            list[at + 1].contains("Released on 2026-01-01."),
            "{}",
            list.join("\n")
        );
        assert!(!list.iter().any(|r| r.contains("Latest")));
        // PgUp moves five builds up and the window follows.
        p.handle_key(key(KeyCode::PageUp));
        let list = open_list(&p, "DSOAL build");
        assert!(
            list.iter().any(|r| r.contains("r665")),
            "{}",
            list.join("\n")
        );
        p.handle_key(key(KeyCode::Enter));
        assert_eq!(p.plan().dsoal_build, Build::Exact("r665".into()));
    }

    #[test]
    fn a_run_takes_the_choices_place() {
        use crate::panel::run::{Finish, RunView};
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        p.screen = Screen::Run(RunView::finished_with(
            vec![(
                "Copying the files into the game's folder".into(),
                Vec::new(),
            )],
            Vec::new(),
            Finish {
                ok: true,
                title: "Installed".into(),
                next: Vec::new(),
                settings: Vec::new(),
                lines: Vec::new(),
                log: None,
            },
        ));
        let rows = screen(&p, 160, 50);
        let status = row_of(&rows, " Status ");
        let done = row_of(&rows, " Installed ");
        let step = row_of(&rows, "Copying the files");
        assert!(status < done && done < step, "{}", rows.join("\n"));
        assert!(!rows.iter().any(|r| r.contains("1. Audio engine")));
        assert!(rows.iter().any(|r| r.contains("[ Back to the game ]")));
    }

    #[test]
    fn setting_pop_ups_are_one_width_with_room_around_their_text() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = ready(&tmp.path().join("home"));
        let mut widths = Vec::new();
        for (kind, title) in [
            (RowKind::Speakers, "Speakers"),
            (RowKind::Arch, "Architecture"),
        ] {
            pick_focus(&mut p, kind);
            p.handle_key(key(KeyCode::Enter));
            let list = open_list(&p, title);
            widths.push(list[0].chars().count());
            // A blank margin row under the top border, and nothing in the two
            // columns inside the side borders.
            assert_eq!(list[1].trim_matches('│').trim(), "", "{}", list.join("\n"));
            for r in &list[1..] {
                let inside: Vec<char> = r.chars().collect();
                assert_eq!(&inside[1..3], [' ', ' '], "{}", list.join("\n"));
            }
            p.handle_key(key(KeyCode::Esc));
        }
        assert_eq!(widths, [usize::from(LIST_W); 2]);

        // Options sit apart: a blank row before each label after the first, and
        // a description too long for one row wraps instead of widening the box.
        pick_focus(&mut p, RowKind::Speakers);
        p.handle_key(key(KeyCode::Enter));
        let list = open_list(&p, "Speakers");
        let second = list
            .iter()
            .position(|r| r.contains("Headphones, without 3D"))
            .unwrap();
        assert_eq!(list[second - 1].trim_matches('│').trim(), "");
        let mut row = p.row(RowKind::Speakers).unwrap().clone();
        row.options[0].help = "word ".repeat(40);
        let lines = list_lines(&row.options, row.chosen, 0, 40);
        assert!(lines.iter().take_while(|l| !l.spans.is_empty()).count() > 3);
    }

    #[test]
    fn the_page_is_a_pop_up_even_on_a_wide_window_with_its_settings_after_the_choices() {
        let tmp = tempfile::tempdir().unwrap();
        let p = ready(&tmp.path().join("home"));
        let rows = screen(&p, 160, 50);
        let title = row_of(&rows, "Test Game ─ Steam");
        let left = (160 - usize::from(LEFT_W)) / 2;
        assert_eq!(
            rows[title].chars().nth(left),
            Some('╭'),
            "{}",
            rows.join("\n")
        );
        // One column: the game settings box comes after the DLL override.
        assert!(row_of(&rows, "5. DLL override") < row_of(&rows, "6. Game settings"));
        assert!(rows
            .iter()
            .any(|r| r.contains("There's no profile for this game")));
    }
}
