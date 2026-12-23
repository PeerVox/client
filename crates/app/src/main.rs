use clap::Parser;
use tracing_subscriber::{fmt, EnvFilter};

fn main() -> anyhow::Result<()> {
    fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let cli = peervox_app::cli::Cli::parse();
    // Runtime explicite : `chat` lance Iced sur le thread principal, hors `block_on`.
    let rt = tokio::runtime::Runtime::new()?;
    if let peervox_app::cli::Commands::Chat { instance } = &cli.command {
        return peervox_app::chat::run_chat(&rt, instance);
    }
    rt.block_on(async {
        bs_secrets::init_default_store()
            .map_err(|e| anyhow::anyhow!("Keyring indisponible : {e}"))?;
        peervox_app::run::run(cli).await
    })
}
