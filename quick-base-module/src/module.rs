//! Initialization contracts for modules with process-wide state.

use crate::error::ModuleInitError;
use crate::registry::{get, get_optional, register};

/// A module that can be initialized once and read globally.
///
/// Implement this trait to mark a module as requiring startup initialization.
/// [`Module::bootstrap`] contains the construction logic; the default
/// [`Module::init`] checks for an existing registration, constructs the value
/// and registers it automatically under [`Module::NAME`].
///
/// Modules whose construction needs arguments additionally implement
/// [`ModuleWithOptions`], which adds [`ModuleWithOptions::init_with_options`].
pub trait Module: Sized + Send + Sync + 'static {
    /// Unique module name used as the registry key.
    const NAME: &'static str;

    /// Error returned when constructing the module fails.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Constructs the module value using the module's default settings.
    ///
    /// Called by [`Module::init`] only when the module is not registered yet.
    fn bootstrap() -> Result<Self, Self::Error>;

    /// Initializes and registers the module, returning the process-wide reference.
    ///
    /// Idempotent: when the module is already registered with the same type the
    /// existing instance is returned without calling [`Module::bootstrap`] again.
    fn init() -> Result<&'static Self, ModuleInitError<Self::Error>> {
        register_once(Self::bootstrap)
    }

    /// Returns the registered process-wide reference.
    ///
    /// Panics with a clear message when [`Module::init`] has not registered the
    /// module or the registered value has an unexpected type.
    fn global() -> &'static Self {
        match get::<Self>(Self::NAME) {
            Ok(value) => value,
            Err(error) => panic!("{error}"),
        }
    }
}

/// A [`Module`] whose construction takes explicit options.
///
/// Implement this trait in addition to [`Module`] when initialization accepts
/// arguments (for example, a fallback key or a config override). It adds
/// [`ModuleWithOptions::Options`] and
/// [`ModuleWithOptions::init_with_options`]; `init()` stays on [`Module`] and
/// uses the module's default construction.
pub trait ModuleWithOptions: Module {
    /// Options consumed by [`ModuleWithOptions::bootstrap_with`].
    type Options: Default;

    /// Constructs the module value from the given options.
    ///
    /// Called by [`ModuleWithOptions::init_with_options`] only when the module
    /// is not registered yet.
    fn bootstrap_with(options: Self::Options) -> Result<Self, Self::Error>;

    /// Initializes and registers the module with the given options, returning
    /// the process-wide reference.
    ///
    /// Idempotent: when the module is already registered with the same type the
    /// existing instance is returned without calling
    /// [`ModuleWithOptions::bootstrap_with`] again (the options are ignored).
    fn init_with_options(
        options: Self::Options,
    ) -> Result<&'static Self, ModuleInitError<Self::Error>> {
        register_once(|| Self::bootstrap_with(options))
    }
}

fn register_once<T: Module>(
    build: impl FnOnce() -> Result<T, T::Error>,
) -> Result<&'static T, ModuleInitError<T::Error>> {
    if let Some(existing) = get_optional::<T>(T::NAME) {
        return Ok(existing);
    }
    let value = build().map_err(ModuleInitError::Module)?;
    match register(T::NAME, value) {
        Ok(registered) => Ok(registered),
        Err(error) => {
            // A concurrent init may have registered the module between the
            // lookup above and register(); reuse it when the type matches.
            if let Some(existing) = get_optional::<T>(T::NAME) {
                Ok(existing)
            } else {
                Err(ModuleInitError::Registry(error))
            }
        }
    }
}
