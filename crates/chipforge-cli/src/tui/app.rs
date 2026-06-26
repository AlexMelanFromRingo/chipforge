use chipforge_core::{ChipInfo, PortInfo};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Ports,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Connect,
    Backup,
    Dump,
}

pub struct App {
    pub ports: Vec<PortInfo>,
    pub selected_port: usize,
    pub focus: Focus,
    pub menu_selected: usize,
    pub chip: Option<ChipInfo>,
    pub log: Vec<String>,
    pub progress: Option<(u64, u64)>,
    pub busy: bool,
    pub status: String,
    pub should_quit: bool,
}

impl App {
    pub fn new(ports: Vec<PortInfo>) -> Self {
        Self {
            ports,
            selected_port: 0,
            focus: Focus::Ports,
            menu_selected: 0,
            chip: None,
            log: Vec::new(),
            progress: None,
            busy: false,
            status: "Select a port, Tab to the menu, Enter to act. q quits.".into(),
            should_quit: false,
        }
    }

    pub fn menu_items() -> [&'static str; 3] {
        ["Connect / Info", "Backup", "Dump 64KB @ 0x0"]
    }

    pub fn log_line(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
        let n = self.log.len();
        if n > 200 {
            self.log.drain(0..n - 200);
        }
    }

    pub fn selected_port_name(&self) -> Option<&str> {
        self.ports.get(self.selected_port).map(|p| p.port_name.as_str())
    }

    /// Pure key handling. Returns an Action to execute, if any.
    pub fn on_key(&mut self, key: KeyEvent) -> Option<Action> {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Ports => Focus::Menu,
                    Focus::Menu => Focus::Ports,
                };
            }
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Down => self.move_selection(1),
            KeyCode::Enter => {
                if !self.busy && self.focus == Focus::Menu {
                    return Some(match self.menu_selected {
                        0 => Action::Connect,
                        1 => Action::Backup,
                        _ => Action::Dump,
                    });
                }
            }
            _ => {}
        }
        None
    }

    fn move_selection(&mut self, delta: i32) {
        match self.focus {
            Focus::Ports => {
                let len = self.ports.len();
                if len > 0 {
                    self.selected_port = wrap(self.selected_port, delta, len);
                }
            }
            Focus::Menu => {
                self.menu_selected = wrap(self.menu_selected, delta, Self::menu_items().len());
            }
        }
    }
}

fn wrap(cur: usize, delta: i32, len: usize) -> usize {
    let c = cur as i32 + delta;
    ((c % len as i32 + len as i32) % len as i32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, ratatui::crossterm::event::KeyModifiers::NONE)
    }

    fn app() -> App {
        // two fake ports
        let p = |n: &str| PortInfo {
            port_name: n.into(),
            vid: Some(0x1A86),
            pid: Some(0x7523),
            product: None,
            converter: chipforge_core::detect_converter(0x1A86, 0x7523),
        };
        App::new(vec![p("COM6"), p("COM7")])
    }

    #[test]
    fn q_quits() {
        let mut a = app();
        assert_eq!(a.on_key(key(KeyCode::Char('q'))), None);
        assert!(a.should_quit);
    }

    #[test]
    fn down_wraps_ports() {
        let mut a = app();
        a.on_key(key(KeyCode::Down));
        assert_eq!(a.selected_port, 1);
        a.on_key(key(KeyCode::Down));
        assert_eq!(a.selected_port, 0); // wrapped
    }

    #[test]
    fn tab_switches_focus_and_enter_returns_action() {
        let mut a = app();
        a.on_key(key(KeyCode::Tab));
        assert_eq!(a.focus, Focus::Menu);
        // menu index 0 → Connect
        assert_eq!(a.on_key(key(KeyCode::Enter)), Some(Action::Connect));
        a.on_key(key(KeyCode::Down));
        assert_eq!(a.on_key(key(KeyCode::Enter)), Some(Action::Backup));
    }

    #[test]
    fn enter_suppressed_while_busy() {
        let mut a = app();
        a.focus = Focus::Menu;
        a.busy = true;
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
    }

    #[test]
    fn log_is_bounded() {
        let mut a = app();
        for i in 0..250 {
            a.log_line(format!("line {i}"));
        }
        assert_eq!(a.log.len(), 200);
        assert_eq!(a.log[0], "line 50");
    }
}
