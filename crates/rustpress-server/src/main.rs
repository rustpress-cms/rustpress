use rustpress_server::install::{Gate, Installer};
use rustpress_server::{App, Config};
use tracing_subscriber::EnvFilter;

/// mimalloc instead of the system allocator: rendering a page allocates a lot, and the allocator of musl (the static
/// binary for shared hosting) is several times slower than glibc's, which mimalloc beats as well.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// What `rustpress --help` prints.
const USAGE: &str = "\
Usage: rustpress [COMMAND]

Serves the WordPress site of the configuration without PHP. Without a command it starts the server
(or answers one request when a web server runs it as CGI).

Commands:
  check          Tell whether RustPress can serve the site: theme, plugins, WordPress files, content
  -h, --help     Print this help
  -V, --version  Print the version and the WordPress release RustPress follows

The configuration comes from the TOML file in RUSTPRESS_CONFIG, the variables RUSTPRESS_*
(RUSTPRESS_DATABASE_URL, RUSTPRESS_WP_ROOT, RUSTPRESS_LISTEN, RUSTPRESS_ALLOW_WRITES, ...) and the
wp-config.php of the WordPress folder. See the README:
https://github.com/rustpress-cms/rustpress#readme
";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Serve,
    Check,
    Help,
    Version,
    Unknown(String),
}

fn command(args: &[String]) -> Command {
    match args.first().map(String::as_str) {
        None => Command::Serve,
        Some("check") if args.len() == 1 => Command::Check,
        Some("-h" | "--help" | "help") => Command::Help,
        Some("-V" | "--version") => Command::Version,
        Some(_) => Command::Unknown(args.join(" ")),
    }
}

fn main() {
    let cgi = rustpress_server::cgi::is_cgi();
    // A CGI request can bring arguments of its own (a query string without `=`); they are not commands.
    let command = if cgi {
        Command::Serve
    } else {
        command(&std::env::args().skip(1).collect::<Vec<_>>())
    };
    match command {
        Command::Help => {
            print!("{USAGE}");
            return;
        }
        Command::Version => {
            println!(
                "rustpress {} (follows WordPress {})",
                env!("CARGO_PKG_VERSION"),
                rustpress_core::WP_VERSION
            );
            return;
        }
        Command::Unknown(args) => {
            eprintln!("rustpress: unknown command or option: {args}\n\n{USAGE}");
            std::process::exit(2);
        }
        Command::Serve | Command::Check => {}
    }
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    if cgi {
        // One request: a thread per core of a large shared host only costs start-up time.
        builder.worker_threads(2);
    }
    let runtime = builder
        .enable_all()
        .thread_stack_size(16 * 1024 * 1024)
        .build()
        .expect("tokio runtime");
    if command == Command::Check {
        let code = runtime.block_on(run_check());
        std::process::exit(code);
    }
    let task = if cgi {
        runtime.spawn(run_cgi())
    } else {
        runtime.spawn(run_server())
    };
    if runtime.block_on(task).is_err() {
        // The task panicked outside of a request handler (those answer with a 500 themselves): the web server
        // still gets an answer in CGI, and the error log its line.
        if cgi {
            rustpress_server::cgi::write_failure(
                "panicked while starting; the message is in the error log of the web server",
            );
        }
        std::process::exit(1);
    }
}

/// One request from the web server (CGI); log lines go to its error log.
async fn run_cgi() {
    use tracing_subscriber::Layer;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let log = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")));
    let statements = rustpress_server::cgi::DbTiming.with_filter(
        tracing_subscriber::filter::Targets::new()
            .with_target("sqlx::query", tracing::Level::TRACE),
    );
    tracing_subscriber::registry()
        .with(log)
        .with(statements)
        .init();
    let started = std::time::Instant::now();
    let result = async {
        let config = rustpress_server::cgi::config().map_err(|e| e.to_string())?;
        rustpress_db::set_one_request(true);
        // The contents of theme and WordPress files for the next process, beside the program (cgi-bin/, which the
        // web server does not hand out as files).
        if let Ok(dir) = std::env::current_dir() {
            rustpress_core::files::use_snapshot(dir.join("rustpress-cache.bin"));
        }
        let router = if config.database_url.is_empty() {
            match Installer::needed(&config).await {
                Some(installer) => installer.router(),
                None => {
                    return Err(rustpress_server::Config::load_with(
                        None,
                        Some(config.wp_root.clone()),
                    )
                    .err()
                    .map_or_else(|| "no database configured".to_owned(), |e| e.to_string()));
                }
            }
        } else {
            match App::for_one_request(config.clone()).await {
                Ok(app) => app.router(),
                // A database without a site (yet): the installer.
                Err(e) => match Installer::needed(&config).await {
                    Some(installer) => installer.router(),
                    None => return Err(e.to_string()),
                },
            }
        };
        let loaded = started.elapsed();
        rustpress_server::cgi::serve(router, started, loaded)
            .await
            .map_err(|e| e.to_string())?;
        rustpress_core::files::save_snapshot();
        tracing::debug!(
            load_ms = loaded.as_secs_f64() * 1000.0,
            total_ms = started.elapsed().as_secs_f64() * 1000.0,
            "cgi request"
        );
        Ok::<_, String>(())
    }
    .await;
    if let Err(message) = result {
        eprintln!("rustpress: {message}");
        rustpress_server::cgi::write_failure(&message);
        std::process::exit(1);
    }
}

/// `rustpress check`: whether RustPress can serve the configured site (exit code 0), or what is missing (2).
async fn run_check() -> i32 {
    let config = match Config::load() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("rustpress: {e}");
            return 1;
        }
    };
    match rustpress_server::check::check(&config).await {
        Ok(items) => {
            let (text, runs) = rustpress_server::check::render(&items);
            print!("{text}");
            if runs { 0 } else { 2 }
        }
        Err(e) => {
            eprintln!("rustpress: {e}");
            1
        }
    }
}

async fn run_server() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    if let Err(message) = run().await {
        eprintln!("rustpress: {message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let load = || {
        Config::load_without_database(
            std::env::var_os("RUSTPRESS_CONFIG").map(std::path::PathBuf::from),
            None,
        )
    };
    let listen = load().map_err(|e| e.to_string())?.listen;
    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
    let gate = Gate::start(Box::new(load)).await?;
    tracing::info!(address = %listener.local_addr().map_err(|e| e.to_string())?, "listening");
    axum::serve(
        listener,
        gate.router()
            .into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await
    .map_err(|e| e.to_string())
}

/// Ctrl+C, or SIGTERM from `docker stop`, systemd or Kubernetes: open requests are answered, then the server ends.
async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_command_line_is_read() {
        assert_eq!(command(&[]), Command::Serve);
        assert_eq!(command(&args(&["check"])), Command::Check);
        assert_eq!(command(&args(&["--help"])), Command::Help);
        assert_eq!(command(&args(&["-h"])), Command::Help);
        assert_eq!(command(&args(&["-V"])), Command::Version);
        assert_eq!(command(&args(&["--version"])), Command::Version);
        assert_eq!(
            command(&args(&["serve", "--port"])),
            Command::Unknown("serve --port".into())
        );
        assert_eq!(
            command(&args(&["check", "x"])),
            Command::Unknown("check x".into())
        );
    }
}
