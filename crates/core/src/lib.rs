pub mod data;
pub mod datasync;
pub mod discord;
pub mod engine;
pub mod i18n;
pub mod log;
pub mod presence;
pub mod process;
pub mod settings;
pub mod setup;
pub mod state;
pub mod telemetry;

/// Dépôt GitHub du projet, au format `<owner>/<repo>`.
pub const REPO: &str = "raidoudou/star-citizen-rpc";

/// Identifiant d'application Discord, injecté à la compilation via
/// `SCRPC_DISCORD_APP_ID`. Vaut `"0"` si la variable n'est pas définie.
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
