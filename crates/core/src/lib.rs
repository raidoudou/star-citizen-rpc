pub mod data;
pub mod datasync;
pub mod discord;
pub mod engine;
pub mod i18n;
pub mod log;
pub mod presence;
pub mod process;
pub mod session;
pub mod settings;
pub mod setup;
pub mod state;
pub mod telemetry;

/// The project's GitHub repository, as `<owner>/<repo>`.
pub const REPO: &str = "raidoudou/star-citizen-rpc";

/// Discord application ID, injected at build time through
/// `SCRPC_DISCORD_APP_ID`. `"0"` when the variable is not set.
pub const DISCORD_APP_ID: &str = match option_env!("SCRPC_DISCORD_APP_ID") {
    Some(id) => id,
    None => "0",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_exist() {
        assert!(!REPO.is_empty());
    }
}
