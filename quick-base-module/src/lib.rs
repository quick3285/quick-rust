//! Process-wide module registry and initialization contract.
//!
//! Modules that need startup initialization implement [`Module`]:
//! [`Module::bootstrap`] constructs the value and the default [`Module::init`]
//! registers it automatically under [`Module::NAME`]. Modules whose bootstrap
//! takes options also implement [`ModuleWithOptions`] and register through
//! [`ModuleWithOptions::init_with_options`]. The registry keeps two
//! separate tables inside one immutable snapshot: the set of registered module
//! names and the map from module name to the registered value. Reads
//! ([`get`], [`get_optional`], [`module_registered`]) are lock-free; writes
//! ([`register`], [`register_module`]) are serialized by one global lock.
//!
//! Values must be `Send + Sync + 'static` and are stored as leaked `&'static`
//! references, so they live until the process exits and are never dropped.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod error;
mod module;
mod registry;

pub use error::{ModuleInitError, RegistryError};
pub use module::{Module, ModuleWithOptions};
pub use registry::{get, get_optional, module_registered, register, register_module};

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn check(condition: bool, message: &str) -> Result<(), String> {
        if condition {
            Ok(())
        } else {
            Err(message.to_string())
        }
    }

    struct Sample {
        id: u32,
    }

    static SAMPLE_BOOTSTRAPS: AtomicUsize = AtomicUsize::new(0);

    impl Module for Sample {
        const NAME: &'static str = "test.module.sample";
        type Error = std::io::Error;

        fn bootstrap() -> Result<Self, Self::Error> {
            SAMPLE_BOOTSTRAPS.fetch_add(1, Ordering::SeqCst);
            Ok(Self { id: 7 })
        }
    }

    #[derive(Debug)]
    struct Failing;

    impl Module for Failing {
        const NAME: &'static str = "test.module.failing";
        type Error = std::io::Error;

        fn bootstrap() -> Result<Self, Self::Error> {
            Err(std::io::Error::other("boom"))
        }
    }

    struct Configured {
        value: u32,
    }

    impl Module for Configured {
        const NAME: &'static str = "test.module.configured";
        type Error = std::io::Error;

        fn bootstrap() -> Result<Self, Self::Error> {
            Ok(Self { value: 0 })
        }
    }

    impl ModuleWithOptions for Configured {
        type Options = u32;

        fn bootstrap_with(options: Self::Options) -> Result<Self, Self::Error> {
            Ok(Self { value: options })
        }
    }

    #[test]
    fn register_and_get_values() -> Result<(), String> {
        let value = register("test.basic", 42u32).map_err(|error| error.to_string())?;
        check(*value == 42, "register should return the stored value")?;
        let fetched = get::<u32>("test.basic").map_err(|error| error.to_string())?;
        check(*fetched == 42, "get should return the registered value")?;
        let optional =
            get_optional::<u32>("test.basic").ok_or("get_optional should find the value")?;
        check(*optional == 42, "get_optional should return the value")?;
        check(
            module_registered("test.basic"),
            "register should mark the module as registered",
        )?;
        Ok(())
    }

    #[test]
    fn unregistered_module_reports_not_registered() -> Result<(), String> {
        check(
            !module_registered("test.missing"),
            "missing module must not be registered",
        )?;
        match get::<u32>("test.missing") {
            Err(RegistryError::NotRegistered { module }) => {
                check(module == "test.missing", "wrong module in error")?;
            }
            other => return Err(format!("expected NotRegistered, got {other:?}")),
        }
        check(
            get_optional::<u32>("test.missing").is_none(),
            "get_optional must return None for missing modules",
        )?;
        Ok(())
    }

    #[test]
    fn duplicates_are_rejected() -> Result<(), String> {
        register("test.duplicate", 1u32).map_err(|error| error.to_string())?;
        match register("test.duplicate", 2u32) {
            Err(RegistryError::AlreadyRegistered { module }) => {
                check(module == "test.duplicate", "wrong module in error")?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        match register_module("test.duplicate") {
            Err(RegistryError::AlreadyRegistered { module }) => {
                check(module == "test.duplicate", "wrong module in error")?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        let original = get::<u32>("test.duplicate").map_err(|error| error.to_string())?;
        check(
            *original == 1,
            "duplicate register must not overwrite the value",
        )?;

        register_module("test.duplicate.marker").map_err(|error| error.to_string())?;
        match register("test.duplicate.marker", 3u32) {
            Err(RegistryError::AlreadyRegistered { module }) => {
                check(module == "test.duplicate.marker", "wrong module in error")?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        Ok(())
    }

    #[test]
    fn module_marker_without_value() -> Result<(), String> {
        register_module("test.marker").map_err(|error| error.to_string())?;
        check(
            module_registered("test.marker"),
            "marker module should be registered",
        )?;
        match get::<u32>("test.marker") {
            Err(RegistryError::NotRegistered { module }) => {
                check(module == "test.marker", "wrong module in error")?;
            }
            other => return Err(format!("expected NotRegistered, got {other:?}")),
        }
        check(
            get_optional::<u32>("test.marker").is_none(),
            "marker module has no value",
        )?;
        match register_module("test.marker") {
            Err(RegistryError::AlreadyRegistered { module }) => {
                check(module == "test.marker", "wrong module in error")?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        Ok(())
    }

    #[test]
    fn type_mismatch_is_reported() -> Result<(), String> {
        register("test.mismatch", String::from("text")).map_err(|error| error.to_string())?;
        match get::<u32>("test.mismatch") {
            Err(RegistryError::TypeMismatch {
                module,
                expected,
                actual,
            }) => {
                check(module == "test.mismatch", "wrong module in error")?;
                check(
                    expected == std::any::type_name::<u32>(),
                    "wrong expected type in error",
                )?;
                check(
                    actual == std::any::type_name::<String>(),
                    "wrong actual type in error",
                )?;
            }
            other => return Err(format!("expected TypeMismatch, got {other:?}")),
        }
        check(
            get_optional::<u32>("test.mismatch").is_none(),
            "get_optional must return None on type mismatch",
        )?;
        Ok(())
    }

    #[test]
    fn module_init_registers_and_is_idempotent() -> Result<(), String> {
        let first = Sample::init().map_err(|error| error.to_string())?;
        check(first.id == 7, "bootstrap value should be returned")?;
        check(
            module_registered(Sample::NAME),
            "init should register the module",
        )?;
        let second = Sample::init().map_err(|error| error.to_string())?;
        check(
            std::ptr::eq(first, second),
            "init should return the same instance",
        )?;
        check(
            SAMPLE_BOOTSTRAPS.load(Ordering::SeqCst) == 1,
            "bootstrap should run once",
        )?;
        let global = Sample::global();
        check(
            std::ptr::eq(first, global),
            "global should return the registered instance",
        )?;
        let fetched = get::<Sample>(Sample::NAME).map_err(|error| error.to_string())?;
        check(
            std::ptr::eq(first, fetched),
            "get should return the registered instance",
        )?;
        Ok(())
    }

    #[test]
    fn init_with_options_passes_options_to_bootstrap() -> Result<(), String> {
        let initialized = Configured::init_with_options(9).map_err(|error| error.to_string())?;
        check(
            initialized.value == 9,
            "bootstrap_with should receive the options",
        )?;
        let defaulted = Configured::init().map_err(|error| error.to_string())?;
        check(
            std::ptr::eq(initialized, defaulted),
            "init should reuse the registered instance",
        )?;
        check(
            defaulted.value == 9,
            "already registered module keeps the value from the first init",
        )?;
        Ok(())
    }

    #[test]
    fn bootstrap_failure_is_reported() -> Result<(), String> {
        match Failing::init() {
            Err(ModuleInitError::Module(error)) => {
                check(error.to_string() == "boom", "wrong bootstrap error")?;
            }
            other => return Err(format!("expected Module error, got {other:?}")),
        }
        check(
            !module_registered(Failing::NAME),
            "failed bootstrap must not register the module",
        )?;
        Ok(())
    }

    #[test]
    fn concurrent_registrations_keep_all_entries() -> Result<(), String> {
        const NAMES: [&str; 8] = [
            "test.concurrent.0",
            "test.concurrent.1",
            "test.concurrent.2",
            "test.concurrent.3",
            "test.concurrent.4",
            "test.concurrent.5",
            "test.concurrent.6",
            "test.concurrent.7",
        ];
        let handles: Vec<_> = NAMES
            .iter()
            .enumerate()
            .map(|(index, &module)| std::thread::spawn(move || register(module, index).map(|_| ())))
            .collect();
        for handle in handles {
            handle
                .join()
                .map_err(|_| "worker thread panicked".to_string())?
                .map_err(|error| error.to_string())?;
        }
        for (index, module) in NAMES.iter().enumerate() {
            let value = get::<usize>(module).map_err(|error| error.to_string())?;
            check(
                *value == index,
                "concurrent registration lost or corrupted an entry",
            )?;
        }
        Ok(())
    }
}
