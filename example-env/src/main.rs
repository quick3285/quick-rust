//! Minimal `quick-env` usage example.
//!
//! The process-wide configuration is installed once at the start of `main`
//! with [`quick_env::init`] and then read through [`quick_env::global`];
//! use `Environment::load` or `Environment::builder` when explicit loading is
//! preferred.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -p example-env -- --env:path=example-env
//! cargo run -p example-env -- --env:path=example-env --env:name=prod --env:host=10.0.0.5
//! ```

use quick_env::{EnvError, Environment};

fn main() -> Result<(), EnvError> {
    quick_env::init()?;
    let env: &'static Environment = quick_env::global();

    println!("name        = {}", env.name().unwrap_or("(unnamed)"));
    println!("server.host = {}", env.get_string("server.host")?);
    println!("server.port = {}", env.get_i64("server.port")?);
    println!("log.level   = {}", env.get_string("log.level")?);
    println!("timeout     = {}s", env.get_i64("server.timeout_seconds")?);

    if let Some(raw) = env.get("server.port") {
        println!("raw port    = {raw}");
    }

    Ok(())
}
