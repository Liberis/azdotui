mod api;
mod app;
mod config;
mod events;
mod ui;
mod utils;

use app::App;
use api::AzDoClient;
use config::Settings;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use events::{poll_event, AppEvent, ConfirmAction, InputMode};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::Duration;
use tokio::time::{interval, MissedTickBehavior};
use tracing::error;
use utils::error::Result;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Load settings from environment
    let settings = Settings::from_env()?;

    // Create API client
    let api_client = AzDoClient::new(settings)?;

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = App::new(api_client);

    // Load initial data
    if let Err(e) = app.load_projects().await {
        error!("Failed to load projects: {}", e);
        app.status_message = format!("Error: {}", e);
    }

    // Run the app
    let result = run_app(&mut terminal, &mut app).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        error!("Application error: {}", e);
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    // Auto-refresh interval for builds (5 seconds)
    let mut refresh_interval = interval(Duration::from_secs(5));
    refresh_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        // Render the UI
        terminal.draw(|f| ui::render(f, app))?;

        // Handle events with a timeout
        tokio::select! {
            // Poll for user input events
            event_result = tokio::task::spawn_blocking(|| poll_event(Duration::from_millis(100))) => {
                if let Ok(Ok(Some(event))) = event_result {
                    handle_event(app, event).await?;
                }
            }

            // Auto-refresh builds every 5 seconds
            _ = refresh_interval.tick() => {
                if app.current_builds_project_id.is_some() {
                    if let Err(e) = app.refresh_builds().await {
                        error!("Failed to refresh builds: {}", e);
                    }
                }
            }
        }

        // Check if we need to refresh builds after triggering pipelines
        if app.needs_builds_refresh {
            if let Err(e) = app.refresh_builds().await {
                error!("Failed to refresh builds: {}", e);
            }
            app.needs_builds_refresh = false;
        }

        // Check if we should quit
        if app.should_quit {
            break;
        }
    }

    Ok(())
}

async fn handle_event(app: &mut App, event: AppEvent) -> Result<()> {
    match &app.input_mode {
        InputMode::Normal => handle_normal_mode(app, event).await?,
        InputMode::EnteringBranch { .. } => handle_input_mode(app, event).await?,
        InputMode::Confirmation { .. } => handle_confirmation_mode(app, event).await?,
    }
    Ok(())
}

async fn handle_normal_mode(app: &mut App, event: AppEvent) -> Result<()> {
    match event {
        AppEvent::Quit => app.should_quit = true,
        AppEvent::SwitchPane => {
            app.active_pane = app.active_pane.next();
            app.status_message = format!("Switched to {} pane", app.active_pane.as_str());
        }
        AppEvent::NavigateUp => app.navigate_up(),
        AppEvent::NavigateDown => app.navigate_down(),
        AppEvent::Select => {
            if let Err(e) = app.handle_selection().await {
                error!("Selection error: {}", e);
                app.status_message = format!("Error: {}", e);
            }
        }
        AppEvent::ToggleSelect => app.toggle_select(),
        AppEvent::TriggerPipelines => {
            if app.active_pane == events::Pane::Pipelines {
                app.input_mode = InputMode::EnteringBranch {
                    prompt: "Enter branch/tag: ".to_string(),
                    buffer: String::new(),
                };
            }
        }
        AppEvent::CancelBuilds => {
            if app.active_pane == events::Pane::Builds {
                app.input_mode = InputMode::Confirmation {
                    prompt: "Cancel all running and queued builds? (y/n): ".to_string(),
                    action: ConfirmAction::CancelBuilds,
                };
            }
        }
        AppEvent::Refresh => {
            if let Err(e) = app.refresh_builds().await {
                error!("Refresh error: {}", e);
                app.status_message = format!("Error: {}", e);
            }
        }
        _ => {}
    }
    Ok(())
}

async fn handle_input_mode(app: &mut App, event: AppEvent) -> Result<()> {
    if let InputMode::EnteringBranch { buffer, .. } = &mut app.input_mode {
        match event {
            AppEvent::Input(c) => {
                buffer.push(c);
            }
            AppEvent::Backspace => {
                buffer.pop();
            }
            AppEvent::Confirm | AppEvent::Select => {
                let branch = buffer.clone();
                app.input_mode = InputMode::Normal;

                if !branch.is_empty() {
                    if let Err(e) = app.trigger_selected_pipelines(branch).await {
                        error!("Failed to trigger pipelines: {}", e);
                        app.status_message = format!("Error: {}", e);
                    }
                }
            }
            AppEvent::Cancel => {
                app.input_mode = InputMode::Normal;
                app.status_message = "Cancelled".to_string();
            }
            _ => {}
        }
    }
    Ok(())
}

async fn handle_confirmation_mode(app: &mut App, event: AppEvent) -> Result<()> {
    if let InputMode::Confirmation { action, .. } = app.input_mode {
        match event {
            AppEvent::Confirm => {
                app.input_mode = InputMode::Normal;
                match action {
                    ConfirmAction::CancelBuilds => {
                        if let Err(e) = app.cancel_running_and_queued_builds().await {
                            error!("Failed to cancel builds: {}", e);
                            app.status_message = format!("Error: {}", e);
                        }
                    }
                    ConfirmAction::TriggerPipelines => {
                        // Not used in confirmation mode
                    }
                }
            }
            AppEvent::Cancel => {
                app.input_mode = InputMode::Normal;
                app.status_message = "Cancelled".to_string();
            }
            _ => {}
        }
    }
    Ok(())
}
