use crossterm::event::{self, Event as CrosstermEvent, KeyCode, KeyEvent, KeyModifiers};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Projects,
    Pipelines,
    Builds,
}

impl Pane {
    pub fn next(&self) -> Self {
        match self {
            Pane::Projects => Pane::Pipelines,
            Pane::Pipelines => Pane::Builds,
            Pane::Builds => Pane::Projects,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Pane::Projects => "Projects",
            Pane::Pipelines => "Pipelines",
            Pane::Builds => "Builds",
        }
    }
}

#[derive(Debug, Clone)]
pub enum InputMode {
    Normal,
    EnteringBranch {
        prompt: String,
        buffer: String,
    },
    Confirmation {
        prompt: String,
        action: ConfirmAction,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    TriggerPipelines,
    CancelBuilds,
}

#[derive(Debug)]
pub enum AppEvent {
    Quit,
    SwitchPane,
    NavigateUp,
    NavigateDown,
    Select,
    ToggleSelect,
    TriggerPipelines,
    CancelBuilds,
    Refresh,
    Input(char),
    Backspace,
    Confirm,
    Cancel,
}

pub fn poll_event(timeout: Duration) -> std::io::Result<Option<AppEvent>> {
    if event::poll(timeout)? {
        match event::read()? {
            CrosstermEvent::Key(key) => Ok(Some(handle_key_event(key))),
            _ => Ok(None),
        }
    } else {
        Ok(None)
    }
}

fn handle_key_event(key: KeyEvent) -> AppEvent {
    match key.code {
        KeyCode::Char('q') | KeyCode::Char('Q') => AppEvent::Quit,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => AppEvent::Quit,
        KeyCode::Tab => AppEvent::SwitchPane,
        KeyCode::Up | KeyCode::Char('k') => AppEvent::NavigateUp,
        KeyCode::Down | KeyCode::Char('j') => AppEvent::NavigateDown,
        KeyCode::Enter => AppEvent::Select,
        KeyCode::Char(' ') => AppEvent::ToggleSelect,
        KeyCode::Char('t') | KeyCode::Char('T') => AppEvent::TriggerPipelines,
        KeyCode::Char('c') | KeyCode::Char('C') => AppEvent::CancelBuilds,
        KeyCode::Char('r') | KeyCode::Char('R') => AppEvent::Refresh,
        KeyCode::Char('y') | KeyCode::Char('Y') => AppEvent::Confirm,
        KeyCode::Char('n') | KeyCode::Char('N') => AppEvent::Cancel,
        KeyCode::Backspace => AppEvent::Backspace,
        KeyCode::Char(c) => AppEvent::Input(c),
        KeyCode::Esc => AppEvent::Cancel,
        _ => AppEvent::Cancel, // Ignore other keys
    }
}
