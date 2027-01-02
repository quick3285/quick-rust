//! Helpers shared by unit tests. Returning `Err` is the failure path, so
//! tests do not rely on assertion macros.

use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use quick_base_env::Env;

/// Fails with both values when they differ.
pub fn ensure_eq<A, B>(actual: A, expected: B) -> Result<(), String>
where
    A: PartialEq<B> + Debug,
    B: Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}"))
    }
}

/// Temporary directory removed on drop.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Creates a unique temporary directory for one test.
    pub fn new() -> Result<Self, String> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("quick-base-lang-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
        Ok(Self { path })
    }

    /// Directory path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes a file relative to this directory, creating parent directories.
    pub fn write(&self, relative: &str, contents: &str) -> Result<(), String> {
        let file = self.path.join(relative);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        fs::write(&file, contents)
            .map_err(|error| format!("cannot write {}: {error}", file.display()))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Writes `env.toml` inside `dir` and loads it with explicit, empty sources.
pub fn load_env(dir: &TempDir, contents: &str) -> Result<Env, String> {
    dir.write("env.toml", contents)?;
    Env::builder()
        .path(dir.path())
        .args(Vec::<String>::new())
        .os_env(Vec::<(String, String)>::new())
        .load()
        .map_err(|error| error.to_string())
}

/// Message keys used by tests to stand in for a module's `src/lang.rs`.
pub mod web_text {
    use crate::LangText;

    /// `title` with English default `Title`.
    pub const TITLE: LangText = LangText::new("web", "title", "Title");
    /// `subtitle` with English default `Subtitle`.
    pub const SUBTITLE: LangText = LangText::new("web", "subtitle", "Subtitle");
    /// `greeting` with English default `Hello {name}`.
    pub const GREETING: LangText = LangText::new("web", "greeting", "Hello {name}");
}
