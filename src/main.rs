mod ai;
mod app;
mod args;
mod cards;
mod eval;
mod game;
mod lang;
mod sound;
mod ui;

use app::App;
use args::{Command, Setup};
use lang::Lang;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
};
use ratatui::crossterm::execute;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(33);

fn main() -> std::io::Result<()> {
    let lang = Lang::detect();
    let args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    let setup = match args::parse(args, lang) {
        Ok(Command::Play(setup)) => setup,
        Ok(Command::Version) => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Err(message) => {
            eprintln!("{message}\n\n{}", args::usage(lang));
            std::process::exit(2);
        }
    };
    ui::detect_colors();
    let mut terminal = ratatui::init();
    capture_mouse();
    let result = run(&mut terminal, lang, setup);
    release_mouse();
    ratatui::restore();
    result
}

/// Bez myši se dá hrát dál, takže chyba nevadí.
fn capture_mouse() {
    // Ratatui po pádu programu obnoví terminál, ale hlášení myši nechá zapnuté.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        release_mouse();
        hook(info);
    }));
    let _ = execute!(std::io::stdout(), EnableMouseCapture);
}

fn release_mouse() {
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    lang: Lang,
    setup: Setup,
) -> std::io::Result<()> {
    let mut app = App::new(rand::random(), lang, setup);
    // Přes SSH by zvuk hrál na vzdáleném počítači, ne u hráče.
    app.sound = std::env::var_os("SSH_CONNECTION").is_none();
    let mut player = sound::Player::new();
    let mut zones = Vec::new();
    let mut last = Instant::now();
    while !app.should_quit {
        // Po uspání počítače nechceme přeskočit půl hry najednou.
        app.update(last.elapsed().as_secs_f64().min(0.1));
        last = Instant::now();
        for sound in app.sounds.drain(..) {
            player.play(sound);
        }
        terminal.draw(|f| ui::draw(f, &app, &mut zones))?;

        while event::poll(FRAME.saturating_sub(last.elapsed()))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                    if ctrl && key.code == KeyCode::Char('c') {
                        return Ok(());
                    }
                    app.handle_key(key.code);
                }
                Event::Mouse(mouse) => app.handle_mouse(mouse, &zones),
                _ => {}
            }
        }
    }
    Ok(())
}
