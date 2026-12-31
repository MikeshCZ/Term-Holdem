mod ai;
mod app;
mod cards;
mod eval;
mod game;
mod lang;
mod ui;

use app::App;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(33);

fn main() -> std::io::Result<()> {
    ui::detect_colors();
    let mut terminal = ratatui::init();
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal) -> std::io::Result<()> {
    let mut app = App::new(rand::random(), lang::Lang::detect());
    let mut last = Instant::now();
    while !app.should_quit {
        // Po uspání počítače nechceme přeskočit půl hry najednou.
        app.update(last.elapsed().as_secs_f64().min(0.1));
        last = Instant::now();
        terminal.draw(|f| ui::draw(f, &app))?;

        while event::poll(FRAME.saturating_sub(last.elapsed()))? {
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return Ok(());
                }
                app.handle_key(key.code);
            }
        }
    }
    Ok(())
}
