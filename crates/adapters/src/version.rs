//! Which version of the engine this program is. The journal keeps it with each start of
//! an agent, so that later it can be told what the agent was given, and `cwk --version`
//! prints it.

/// The number of the version. The folder with the files of the engine is named by it.
pub const NUMBER: &str = env!("CARGO_PKG_VERSION");

/// Return the commit it was built from and whether files were changed since, or nothing
/// if it was built outside of git. `build.rs` asks for both.
pub fn built_from() -> Vec<(String, String)> {
    let known = [
        ("commit", option_env!("CWK_COMMIT")),
        ("changed", option_env!("CWK_HAS_CHANGES")),
    ];
    let known = known.into_iter();
    known
        .filter_map(|(name, value)| Some((name.to_string(), value?.to_string())))
        .collect()
}
