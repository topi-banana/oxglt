//! oxglt-cli: an interactive TUI for the oxglt redstone engine.
//!
//! Place and remove blocks, step or auto-run game ticks, and inspect block
//! states, signals and pending ticks in a live world view.

mod app;
mod blocks;
mod ui;

use std::io::{self, stdout};
use std::time::Instant;

use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
};

use app::{App, Config};

#[derive(Parser)]
#[command(
    name = "oxglt-cli",
    version,
    about = "Interactive TUI for the oxglt redstone engine"
)]
struct Args {
    /// Auto-tick speed in ticks per second (1-120).
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=120))]
    tps: u32,

    /// Start with auto-tick playing.
    #[arg(long)]
    play: bool,

    /// Start without the 32x32 solid floor at y=0.
    #[arg(long)]
    no_floor: bool,

    /// Initial top-view layer (y, 0-383).
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(i32).range(0..=383))]
    layer: i32,
}

fn main() -> io::Result<()> {
    let args = Args::parse();

    // Disable mouse capture on panic; ratatui's init wraps this hook with its
    // own terminal-restore hook, so both run.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        hook(info);
    }));

    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(err) => {
            eprintln!("oxglt-cli: failed to initialize terminal: {err}");
            return Err(err);
        }
    };
    let result = execute!(stdout(), EnableMouseCapture).and_then(|()| run(&mut terminal, args));
    let _ = execute!(stdout(), DisableMouseCapture);
    let _ = terminal.show_cursor();
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, args: Args) -> io::Result<()> {
    let mut app = App::new(Config {
        tps: args.tps,
        play: args.play,
        floor: !args.no_floor,
        layer: args.layer,
    });

    while !app.quit {
        terminal.draw(|frame| ui::draw(frame, &mut app))?;

        let timeout = app.poll_timeout(Instant::now());
        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) => app.handle_key(key),
                Event::Mouse(mouse) => app.handle_mouse(mouse),
                // Resize is picked up by the next draw; focus events are ignored.
                _ => {}
            }
        }
        app.advance_autoplay(Instant::now());
    }
    Ok(())
}
