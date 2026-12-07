//! The terminal's keys as the panel takes them.

use eax_restore::panel;
use ratatui::crossterm::event;

pub fn code(c: event::KeyCode) -> panel::KeyCode {
    use event::KeyCode as T;
    use panel::KeyCode as P;
    match c {
        T::Up => P::Up,
        T::Down => P::Down,
        T::Left => P::Left,
        T::Right => P::Right,
        T::Tab => P::Tab,
        T::BackTab => P::BackTab,
        T::PageUp => P::PageUp,
        T::PageDown => P::PageDown,
        T::Home => P::Home,
        T::End => P::End,
        T::Enter => P::Enter,
        T::Esc => P::Esc,
        T::Char(c) => P::Char(c),
        _ => P::Other,
    }
}

pub fn event(e: event::KeyEvent) -> panel::KeyEvent {
    panel::KeyEvent::new(code(e.code))
}
