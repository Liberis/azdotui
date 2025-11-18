pub mod components;

use crate::app::App;
use crate::events::{InputMode, Pane};
use crate::utils::tree::TreeNode;
use crate::api::models::Pipeline;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(frame.area());

    // Main content area (split into 3 panes)
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(33),
            Constraint::Percentage(34),
        ])
        .split(chunks[0]);

    // Render the three panes
    render_projects_pane(frame, app, panes[0]);
    render_pipelines_pane(frame, app, panes[1]);
    render_builds_pane(frame, app, panes[2]);

    // Render status bar
    render_status_bar(frame, app, chunks[1]);
}

fn render_projects_pane(frame: &mut Frame, app: &App, area: Rect) {
    let is_active = app.active_pane == Pane::Projects;
    let border_style = if is_active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };

    let items: Vec<ListItem> = app
        .projects
        .iter()
        .enumerate()
        .map(|(i, project)| {
            let style = if i == app.projects_selected {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(project.name.clone()).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Projects")
            .border_style(border_style),
    );

    frame.render_widget(list, area);
}

fn render_pipelines_pane(frame: &mut Frame, app: &App, area: Rect) {
    let is_active = app.active_pane == Pane::Pipelines;
    let border_style = if is_active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };

    let mut items = Vec::new();
    let mut current_index = 0;

    for node in &app.pipelines_tree {
        render_tree_node(node, &mut items, 0, app.pipelines_selected, &mut current_index);
    }

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Pipelines")
            .border_style(border_style),
    );

    frame.render_widget(list, area);
}

fn render_tree_node(
    node: &TreeNode<Pipeline>,
    items: &mut Vec<ListItem>,
    depth: usize,
    selected_index: usize,
    current_index: &mut usize,
) {
    let indent = "  ".repeat(depth);
    let is_selected = *current_index == selected_index;

    let checkbox = if node.is_selected { "[x] " } else { "[ ] " };
    let expand_icon = if node.is_folder() {
        if node.is_expanded {
            "[-] "
        } else {
            "[+] "
        }
    } else {
        ""
    };

    let mut style = Style::default();
    if is_selected {
        style = style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
    }
    if node.is_folder() {
        style = style.fg(Color::Green);
    }

    let line = format!("{}{}{}{}", indent, expand_icon, checkbox, node.name);
    items.push(ListItem::new(line).style(style));

    *current_index += 1;

    if node.is_expanded {
        for child in &node.children {
            render_tree_node(child, items, depth + 1, selected_index, current_index);
        }
    }
}

fn render_builds_pane(frame: &mut Frame, app: &App, area: Rect) {
    let is_active = app.active_pane == Pane::Builds;
    let border_style = if is_active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };

    let mut items = Vec::new();

    let categories = ["succeeded", "failed", "warning", "queued", "running"];
    for category in &categories {
        if let Some(builds) = app.builds_by_category.get(*category) {
            if !builds.is_empty() {
                // Category header
                let header_style = Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD);
                items.push(ListItem::new(format!("== {} ==", category.to_uppercase())).style(header_style));

                // Builds (limit to 5 per category)
                for build in builds.iter().take(5) {
                    let style = match *category {
                        "succeeded" => Style::default().fg(Color::Green),
                        "failed" => Style::default().fg(Color::Red),
                        "warning" => Style::default().fg(Color::Yellow),
                        "queued" => Style::default().fg(Color::Blue),
                        "running" => Style::default().fg(Color::Cyan),
                        _ => Style::default(),
                    };

                    let text = format!(
                        "{} #{}: {} at {}",
                        build.definition.name,
                        build.build_number,
                        build.result.as_ref().map(|r| format!("{:?}", r)).unwrap_or_else(|| "In Progress".to_string()),
                        build.display_time()
                    );

                    items.push(ListItem::new(text).style(style));
                }
            }
        }
    }

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Builds")
            .border_style(border_style),
    );

    frame.render_widget(list, area);
}

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let mut text = vec![Line::from(vec![
        Span::raw(&app.status_message),
    ])];

    // Show input prompt if in input mode
    match &app.input_mode {
        InputMode::EnteringBranch { prompt, buffer } => {
            text.push(Line::from(vec![
                Span::styled(prompt, Style::default().fg(Color::Yellow)),
                Span::raw(buffer),
                Span::styled("_", Style::default().fg(Color::Yellow)),
            ]));
        }
        InputMode::Confirmation { prompt, .. } => {
            text.push(Line::from(vec![
                Span::styled(prompt, Style::default().fg(Color::Yellow)),
            ]));
        }
        InputMode::Normal => {
            text.push(Line::from(vec![
                Span::raw("Tab: Switch | ↑↓: Navigate | Enter: Select | Space: Toggle | t: Trigger | c: Cancel | q: Quit"),
            ]));
        }
    }

    let paragraph = Paragraph::new(text).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Status")
            .border_style(Style::default().fg(Color::White)),
    );

    frame.render_widget(paragraph, area);
}
