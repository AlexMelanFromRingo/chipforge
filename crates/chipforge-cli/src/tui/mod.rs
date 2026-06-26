//! Interactive terminal UI for chipforge.
pub mod app;
pub mod ui;

use crate::cli::Cli;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::time::Duration;

/// Launch the TUI. Restores the terminal on every exit path.
pub fn run(_cli: &Cli) -> anyhow::Result<()> {
    let mut terminal = ratatui::init();
    let result = (|| -> anyhow::Result<()> {
        loop {
            terminal.draw(|frame| {
                let area = frame.area();
                frame.render_widget(
                    ratatui::widgets::Paragraph::new("chipforge TUI — press q to quit")
                        .block(ratatui::widgets::Block::bordered().title("chipforge")),
                    area,
                );
            })?;
            if event::poll(Duration::from_millis(200))? {
                if let Event::Key(k) = event::read()? {
                    if k.kind == KeyEventKind::Press && k.code == KeyCode::Char('q') {
                        break;
                    }
                }
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result
}
