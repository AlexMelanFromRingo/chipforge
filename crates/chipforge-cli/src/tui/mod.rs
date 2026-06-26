//! Interactive terminal UI for chipforge.
pub mod app;
pub mod ui;

use crate::cli::Cli;
use crate::commands::{backup_input, backups_dir, now_unix, open_programmer};
use app::{Action, App};
use chipforge_core::{GateOutcome, ProgressSink, ensure_backup_gate};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use std::time::Duration;

/// A ProgressSink that updates the App and redraws the terminal between chunks.
struct TuiProgress<'a> {
    app: &'a mut App,
    term: &'a mut DefaultTerminal,
}

impl ProgressSink for TuiProgress<'_> {
    fn start(&mut self, total: u64) {
        self.app.progress = Some((0, total));
        self.redraw();
    }
    fn advance(&mut self, by: u64) {
        if let Some((done, total)) = self.app.progress {
            self.app.progress = Some((done + by, total));
        }
        self.redraw();
    }
    fn finish(&mut self) {
        self.app.progress = None;
    }
}

impl TuiProgress<'_> {
    fn redraw(&mut self) {
        // Disjoint field borrows: term (mut) + app (shared) in the closure.
        let app = &*self.app;
        let _ = self.term.draw(|f| ui::render(f, app));
    }
}

pub fn run(cli: &Cli) -> anyhow::Result<()> {
    let ports = list_ports_or_sim(cli);
    let mut app = App::new(ports);
    let mut terminal = ratatui::init();

    let result = (|| -> anyhow::Result<()> {
        loop {
            terminal.draw(|f| ui::render(f, &app))?;
            if app.should_quit {
                break;
            }
            if event::poll(Duration::from_millis(150))?
                && let Event::Key(k) = event::read()?
                && k.kind == KeyEventKind::Press
                && let Some(action) = app.on_key(k)
            {
                execute(cli, &mut app, &mut terminal, action);
            }
        }
        Ok(())
    })();

    ratatui::restore();
    result
}

fn list_ports_or_sim(cli: &Cli) -> Vec<chipforge_core::PortInfo> {
    if cli.sim {
        return vec![chipforge_core::PortInfo {
            port_name: "SIM".into(),
            vid: Some(0x1A86),
            pid: Some(0x7523),
            product: Some("ESP8266 simulator".into()),
            converter: chipforge_core::detect_converter(0x1A86, 0x7523),
        }];
    }
    chipforge_core::list_ports().unwrap_or_default()
}

/// Run an action synchronously, logging any error rather than aborting the UI.
fn execute(cli: &Cli, app: &mut App, term: &mut DefaultTerminal, action: Action) {
    app.busy = true;
    app.progress = None;
    app.status = "Working… (input paused until the operation finishes)".into();
    let _ = term.draw(|f| ui::render(f, app));
    if let Err(e) = try_execute(cli, app, term, action) {
        app.log_line(format!("error: {e}"));
    }
    app.busy = false;
    app.progress = None;
    app.status = "Done. q quits, Tab switches panes.".into();
}

fn try_execute(
    cli: &Cli,
    app: &mut App,
    term: &mut DefaultTerminal,
    action: Action,
) -> anyhow::Result<()> {
    // Honor the port selected in the TUI list (real hardware only; --sim ignores it).
    let mut effective = cli.clone();
    if !cli.sim
        && let Some(port) = app.selected_port_name()
    {
        effective.port = Some(port.to_string());
    }
    let mut prog = open_programmer(&effective)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    app.chip = Some(info.clone());
    app.log_line(format!("connected: {}", info.kind));
    match action {
        Action::Connect => {}
        Action::Backup => {
            let input = backup_input(&info)?;
            let dir = backups_dir()?;
            let outcome = {
                let mut p = TuiProgress { app, term };
                ensure_backup_gate(
                    &mut *prog,
                    &input,
                    &dir,
                    now_unix(),
                    cli.i_have_backup,
                    &mut p,
                )?
            };
            match outcome {
                GateOutcome::AlreadyBackedUp(p) => {
                    app.log_line(format!("backup exists: {}", p.display()))
                }
                GateOutcome::AutoBackedUp(p) => {
                    app.log_line(format!("backup written: {}", p.display()))
                }
                GateOutcome::Overridden => app.log_line("backup gate overridden".to_string()),
            }
        }
        Action::Dump => {
            let len = 0x1_0000u32;
            let data = {
                let mut p = TuiProgress { app, term };
                prog.read_flash(0, len, &mut p)?
            };
            let out = backups_dir()?.join(format!("dump-{}-0x0-{len:x}.bin", now_unix()));
            std::fs::create_dir_all(out.parent().unwrap())?;
            std::fs::write(&out, &data)?;
            app.log_line(format!("dumped {} bytes -> {}", data.len(), out.display()));
        }
    }
    Ok(())
}
