use clap::Parser;
use tracing_subscriber::{fmt, EnvFilter};
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let cli = backspace_app::cli::Cli::parse();
    bs_secrets::init_default_store().map_err(|e| anyhow::anyhow!("Keyring indisponible : {e}"))?;
    backspace_app::run::run(cli).await
}
