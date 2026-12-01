use std::env;
use std::io::{self, IsTerminal};
use std::panic;
use std::path::PathBuf;

use crossterm::cursor::SetCursorStyle;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::{
    event, execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use desk_tui::app::App;
use desk_tui::input::handle_event;
use desk_tui::ui::render_ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The editor needs a real terminal on both ends. Bail out early with a
    // clear message instead of crossterm's opaque "No such device or address"
    // (ENXIO) error when stdin/stdout are redirected, e.g. `desk-tui </dev/null`.
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!(
            "desk: interactive terminal required — run the TUI in a real terminal (stdin and stdout must be a TTY)."
        );
        std::process::exit(2);
    }

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableMouseCapture,
        SetCursorStyle::BlinkingBar
    )?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Setup panic hook to restore terminal state if panic occurs
    let original_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(
            io::stdout(),
            LeaveAlternateScreen,
            DisableMouseCapture,
            SetCursorStyle::DefaultUserShape
        );
        original_hook(panic_info);
    }));

    // Parse command line arguments
    let args: Vec<String> = env::args().collect();
    let initial_path = if args.len() > 1 {
        Some(PathBuf::from(&args[1]))
    } else {
        None
    };

    let mut app = App::new(initial_path.as_deref());

    // Event loop
    while app.running {
        app.tick();
        app.cleanup_toasts();

        // Update terminal size for mouse click detection
        if let Ok(size) = terminal.size() {
            app.set_terminal_size(size.width, size.height);
        }

        terminal.draw(|f| render_ui(f, &mut app))?;

        if event::poll(std::time::Duration::from_millis(50))?
            && let Ok(evt) = event::read()
        {
            handle_event(&mut app, evt);
        }
    }

    // Terminal teardown
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        SetCursorStyle::DefaultUserShape
    )?;
    terminal.show_cursor()?;

    Ok(())
}
