use clap::{Parser, Subcommand};
#[derive(Parser)]
#[command(name="backspace",version,about="Client Backspace",long_about=None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}
#[derive(Subcommand)]
pub enum Commands {
    Login {
        #[arg(long)]
        instance: String,
        #[arg(long)]
        username: String,
        #[arg(long)]
        password_stdin: bool,
    },
    Register {
        #[arg(long)]
        instance: String,
        #[arg(long)]
        username: String,
        #[arg(long)]
        invite: Option<String>,
        #[arg(long)]
        password_stdin: bool,
    },
    Connect {
        #[arg(long)]
        instance: String,
        #[arg(long, default_value = "10")]
        timeout: u64,
        #[arg(long)]
        stay: bool,
    },
    /// Ouvre l'interface graphique (espaces, canaux, messages).
    Chat {
        #[arg(long)]
        instance: String,
    },
    Logout {
        #[arg(long)]
        instance: String,
    },
}
#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    #[test]
    fn parses_login() {
        assert!(Cli::try_parse_from([
            "backspace",
            "login",
            "--instance",
            "https://example.com",
            "--username",
            "test",
            "--password-stdin"
        ])
        .is_ok())
    }
    #[test]
    fn parses_connect() {
        assert!(Cli::try_parse_from([
            "backspace",
            "connect",
            "--instance",
            "https://example.com",
            "--timeout",
            "20"
        ])
        .is_ok())
    }
    #[test]
    fn parses_logout() {
        assert!(
            Cli::try_parse_from(["backspace", "logout", "--instance", "https://example.com"])
                .is_ok()
        )
    }
    #[test]
    fn disallows_password_argument() {
        assert!(Cli::try_parse_from([
            "backspace",
            "login",
            "--instance",
            "https://example.com",
            "--username",
            "u",
            "--password",
            "secret"
        ])
        .is_err())
    }
    #[test]
    fn parses_chat() {
        assert!(
            Cli::try_parse_from(["backspace", "chat", "--instance", "https://example.com"]).is_ok()
        )
    }
    #[test]
    fn version_flag_reports_the_package_version() {
        let e = Cli::try_parse_from(["backspace", "--version"])
            .err()
            .unwrap();
        assert_eq!(e.kind(), clap::error::ErrorKind::DisplayVersion);
        assert!(e.to_string().contains(env!("CARGO_PKG_VERSION")));
    }
}
