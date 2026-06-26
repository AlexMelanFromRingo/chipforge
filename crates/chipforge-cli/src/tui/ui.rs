use crate::tui::app::{App, Focus};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Gauge, List, ListItem, Paragraph, Wrap};

/// Render the whole TUI for the current `App` state.
pub fn render(frame: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(8),
        ])
        .split(frame.area());

    // Status line
    frame.render_widget(Paragraph::new(app.status.clone()), root[0]);

    // Middle: ports | (device info / actions)
    let mid = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(root[1]);

    render_ports(frame, app, mid[0]);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(5)])
        .split(mid[1]);
    render_device(frame, app, right[0]);
    render_menu(frame, app, right[1]);

    // Bottom: log + optional gauge
    render_bottom(frame, app, root[2]);
}

fn sel_style(active: bool) -> Style {
    if active {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    }
}

fn render_ports(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Ports;
    let items: Vec<ListItem> = app
        .ports
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let conv = p.converter.map(|c| c.name).unwrap_or("unknown");
            let line = format!("{}  [{conv}]", p.port_name);
            ListItem::new(line).style(sel_style(focused && i == app.selected_port))
        })
        .collect();
    let items = if items.is_empty() {
        vec![ListItem::new("(no serial ports found)")]
    } else {
        items
    };
    let title = if focused { "Ports*" } else { "Ports" };
    frame.render_widget(List::new(items).block(Block::bordered().title(title)), area);
}

fn render_device(frame: &mut Frame, app: &App, area: Rect) {
    let body = match &app.chip {
        None => {
            "Not connected.\nSelect a port, Tab to Actions, Enter 'Connect / Info'.".to_string()
        }
        Some(c) => {
            let mac = c
                .mac
                .map(|m| m.to_string())
                .unwrap_or_else(|| "(unknown)".into());
            let fs = c
                .flash_size
                .map(|s| s.to_string())
                .unwrap_or_else(|| "(unknown — needs stub)".into());
            format!(
                "Chip:  {}\nMAC:   {mac}\nFlash: {fs}\nFeat:  {}",
                c.kind,
                c.features.join(", ")
            )
        }
    };
    frame.render_widget(
        Paragraph::new(body)
            .block(Block::bordered().title("Device"))
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn render_menu(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Menu;
    let items: Vec<ListItem> = App::menu_items()
        .iter()
        .enumerate()
        .map(|(i, label)| ListItem::new(*label).style(sel_style(focused && i == app.menu_selected)))
        .collect();
    let title = if focused { "Actions*" } else { "Actions" };
    frame.render_widget(List::new(items).block(Block::bordered().title(title)), area);
}

fn render_bottom(frame: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(area);

    let tail = app
        .log
        .iter()
        .rev()
        .take(rows[0].height.saturating_sub(2) as usize)
        .rev();
    let lines: Vec<Line> = tail.map(|l| Line::from(l.clone())).collect();
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title("Log")),
        rows[0],
    );

    let (done, total) = app.progress.unwrap_or((0, 0));
    let ratio = if total > 0 {
        (done as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let label = if total > 0 {
        format!("{done}/{total}")
    } else {
        "idle".into()
    };
    frame.render_widget(
        Gauge::default()
            .block(Block::bordered().title("Progress"))
            .ratio(ratio)
            .label(label),
        rows[1],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::App;
    use chipforge_core::{ChipInfo, ChipKind, FlashSize, Mac, PortInfo};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;

    fn buf_text(buf: &Buffer) -> String {
        let area = *buf.area();
        let mut s = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    fn app_with_chip() -> App {
        let mut a = App::new(vec![PortInfo {
            port_name: "COM6".into(),
            vid: Some(0x1A86),
            pid: Some(0x7523),
            product: None,
            converter: chipforge_core::detect_converter(0x1A86, 0x7523),
        }]);
        a.chip = Some(ChipInfo {
            kind: ChipKind::Esp8266,
            mac: Some(Mac([0x84, 0xcc, 0xa8, 0xa4, 0x4c, 0x09])),
            flash_size: Some(FlashSize::_4Mb),
            flash_jedec: Some(0x1640EF),
            features: vec!["Wi-Fi".into()],
        });
        a.log_line("ready");
        a.progress = Some((50, 100));
        a
    }

    fn render_to_string(app: &App) -> String {
        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        term.draw(|f| render(f, app)).unwrap();
        buf_text(term.backend().buffer())
    }

    #[test]
    fn renders_port_and_converter() {
        let text = render_to_string(&app_with_chip());
        assert!(text.contains("COM6"));
        assert!(text.contains("CH340"));
        assert!(text.contains("Ports"));
        assert!(text.contains("Actions"));
    }

    #[test]
    fn renders_chip_info_and_menu() {
        let text = render_to_string(&app_with_chip());
        assert!(text.contains("ESP8266"));
        assert!(text.contains("84:cc:a8:a4:4c:09"));
        assert!(text.contains("4MB"));
        assert!(text.contains("Backup"));
    }

    #[test]
    fn renders_log_and_progress() {
        let text = render_to_string(&app_with_chip());
        assert!(text.contains("ready"));
        assert!(text.contains("50/100"));
    }
}
