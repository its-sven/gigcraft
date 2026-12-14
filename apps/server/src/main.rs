//! `gigcraft-server`: one GigCraft library in the browser.
//!
//! ```sh
//! gigcraft-server user add anna --role admin --data ~/gigcraft-data
//! gigcraft-server serve --library ~/Music/Gigs --data ~/gigcraft-data
//! ```
//!
//! Exit codes: 0 ok, 1 an error, 2 bad usage.

use clap::{Parser, Subcommand};
use gigcraft_server::users::{self, Role, SetOutcome, UserStore};
use gigcraft_server::{Config, PublicUrl, add_admin_hint, build, serve, shutdown_signal};
use std::io::{BufRead, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "gigcraft-server",
    version,
    about = "Serve one GigCraft library to browsers, with users and roles"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Run the server.
    Serve {
        /// The library folder (must already exist).
        #[arg(long)]
        library: PathBuf,
        /// Folder for the server's own data (users.toml).
        #[arg(long)]
        data: PathBuf,
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        /// The address browsers use, e.g. https://band.example.org (behind a proxy).
        #[arg(long)]
        public_url: Option<String>,
        /// Take the client address from X-Forwarded-For (only behind your own proxy).
        #[arg(long)]
        trust_proxy: bool,
    },
    /// Manage users.
    User {
        #[command(subcommand)]
        command: UserCmd,
    },
}

#[derive(Subcommand, Debug)]
enum UserCmd {
    /// Add a user (or change an existing user's role and password). The
    /// password comes from stdin: one line, or a prompt on a terminal.
    Add {
        name: String,
        /// viewer, member, leader or admin.
        #[arg(long)]
        role: String,
        #[arg(long)]
        data: PathBuf,
    },
    /// List users and their roles.
    List {
        #[arg(long)]
        data: PathBuf,
    },
    /// Remove a user.
    Remove {
        name: String,
        #[arg(long)]
        data: PathBuf,
    },
    /// Set a user's password (from stdin or a prompt).
    Password {
        name: String,
        #[arg(long)]
        data: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Cmd::Serve {
            library,
            data,
            listen,
            public_url,
            trust_proxy,
        } => run_server(library, data, listen, public_url.as_deref(), trust_proxy),
        Cmd::User { command } => user(command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gigcraft-server: {e}");
            ExitCode::from(1)
        }
    }
}

fn run_server(
    library: PathBuf,
    data: PathBuf,
    listen: SocketAddr,
    public_url: Option<&str>,
    trust_proxy: bool,
) -> Result<(), String> {
    let public = public_url.map(PublicUrl::parse).transpose()?;
    let mut config = Config::new(library, data);
    config.public_url = public.clone();
    config.trust_proxy = trust_proxy;
    let (app, _state) = build(&config)?;
    if !listen.ip().is_loopback() && !public.as_ref().is_some_and(|p| p.https) {
        eprintln!(
            "warning: listening on {listen} without an https --public-url. Passwords and \
             sessions cross the network in clear text: put the server behind HTTPS \
             (see the Caddy setup in docs/server.md) and pass --public-url https://…"
        );
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start: {e}"))?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(listen)
            .await
            .map_err(|e| format!("cannot listen on {listen}: {e}"))?;
        let shown = public
            .as_ref()
            .map_or_else(|| format!("http://{listen}"), |p| p.origin.clone());
        eprintln!(
            "GigCraft server {} serving {} at {shown}",
            env!("CARGO_PKG_VERSION"),
            config
                .library
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
        serve(listener, app, shutdown_signal()).await;
        eprintln!("stopped");
        Ok(())
    })
}

/// A password from a prompt (twice, without echo) or one line of stdin.
fn read_password() -> Result<String, String> {
    let stdin = std::io::stdin();
    let password = if stdin.is_terminal() {
        let first = rpassword::prompt_password("Password: ").map_err(|e| e.to_string())?;
        let again = rpassword::prompt_password("Again: ").map_err(|e| e.to_string())?;
        if first != again {
            return Err("the passwords differ".into());
        }
        first
    } else {
        let mut line = String::new();
        stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("cannot read the password: {e}"))?;
        line.trim_end_matches(['\r', '\n']).to_string()
    };
    users::check_new_password(&password).map_err(|e| e.to_string())?;
    Ok(password)
}

fn open_store(data: &Path) -> Result<UserStore, String> {
    UserStore::open(data).map_err(|e| e.to_string())
}

fn user(cmd: UserCmd) -> Result<(), String> {
    match cmd {
        UserCmd::Add { name, role, data } => {
            let role =
                Role::parse(&role).ok_or_else(|| users::UserError::InvalidRole.to_string())?;
            if !users::valid_name(&name) {
                return Err(users::UserError::InvalidName.to_string());
            }
            let mut store = open_store(&data)?;
            let password = read_password()?;
            let hash = users::hash_password(&password).map_err(|e| e.to_string())?;
            match store
                .set(&name, role, Some(hash))
                .map_err(|e| e.to_string())?
            {
                SetOutcome::Created => println!("added {name} ({})", role.as_str()),
                SetOutcome::Updated { .. } => println!("updated {name} ({})", role.as_str()),
            }
            Ok(())
        }
        UserCmd::List { data } => {
            let store = open_store(&data)?;
            let mut out = std::io::stdout().lock();
            for u in store.list() {
                let _ = writeln!(out, "{}\t{}", u.name, u.role.as_str());
            }
            if store.admins() == 0 {
                eprintln!("no admin yet: {}", add_admin_hint(&data));
            }
            Ok(())
        }
        UserCmd::Remove { name, data } => {
            let mut store = open_store(&data)?;
            let removed = store.remove(&name).map_err(|e| e.to_string())?;
            println!("removed {}", removed.name);
            Ok(())
        }
        UserCmd::Password { name, data } => {
            let mut store = open_store(&data)?;
            if store.get(&name).is_none() {
                return Err(users::UserError::NotFound.to_string());
            }
            let password = read_password()?;
            let hash = users::hash_password(&password).map_err(|e| e.to_string())?;
            store.set_password(&name, hash).map_err(|e| e.to_string())?;
            println!("password changed for {name}");
            Ok(())
        }
    }
}
