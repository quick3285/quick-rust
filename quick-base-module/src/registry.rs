//! Process-wide module tables: registered module names and their values.
//!
//! Two separate maps live inside one immutable snapshot so that registering a
//! value updates both the module set and the value map atomically for readers.
//! Reads load the snapshot lock-free; writes are serialized by one mutex and
//! publish a fresh snapshot.

use std::any::{Any, type_name};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

use arc_swap::ArcSwap;

use crate::error::RegistryError;

type AnyValue = &'static (dyn Any + Send + Sync);

/// Registered values keyed by module name.
type ValueTable = HashMap<&'static str, ValueEntry>;

/// Registered module names, including modules without a stored value.
type ModuleTable = HashSet<&'static str>;

#[derive(Clone, Copy)]
struct ValueEntry {
    type_name: &'static str,
    value: AnyValue,
}

#[derive(Clone, Default)]
struct RegistrySnapshot {
    modules: ModuleTable,
    values: ValueTable,
}

static SNAPSHOT: LazyLock<ArcSwap<RegistrySnapshot>> =
    LazyLock::new(|| ArcSwap::from_pointee(RegistrySnapshot::default()));
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Registers `value` under the module name `module`.
///
/// The value is leaked to obtain a `&'static` reference and marked as registered
/// in the module table within the same snapshot swap. Fails with
/// [`RegistryError::AlreadyRegistered`] when the module name is already taken,
/// and with [`RegistryError::WriteLockPoisoned`] when the write lock is poisoned.
pub fn register<T: Any + Send + Sync>(
    module: &'static str,
    value: T,
) -> Result<&'static T, RegistryError> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| RegistryError::WriteLockPoisoned)?;
    let current = SNAPSHOT.load_full();
    if current.modules.contains(module) {
        return Err(RegistryError::AlreadyRegistered { module });
    }
    let leaked: &'static T = Box::leak(Box::new(value));
    let entry = ValueEntry {
        type_name: type_name::<T>(),
        value: leaked,
    };
    let mut next = (*current).clone();
    next.modules.insert(module);
    next.values.insert(module, entry);
    SNAPSHOT.store(Arc::new(next));
    Ok(leaked)
}

/// Marks `module` as registered without storing a value.
///
/// Use this for modules that have no process-wide instance. Fails with
/// [`RegistryError::AlreadyRegistered`] when the name is already registered, and
/// with [`RegistryError::WriteLockPoisoned`] when the write lock is poisoned.
pub fn register_module(module: &'static str) -> Result<(), RegistryError> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| RegistryError::WriteLockPoisoned)?;
    let current = SNAPSHOT.load_full();
    if current.modules.contains(module) {
        return Err(RegistryError::AlreadyRegistered { module });
    }
    let mut next = (*current).clone();
    next.modules.insert(module);
    SNAPSHOT.store(Arc::new(next));
    Ok(())
}

/// Returns the value registered for `module`, upcast to `T`.
///
/// Reading is lock-free. Fails with [`RegistryError::NotRegistered`] when the
/// module has no registered value (including modules registered only through
/// [`register_module`]) and with [`RegistryError::TypeMismatch`] when the
/// registered value is not a `T`.
pub fn get<T: Any + Send + Sync>(module: &'static str) -> Result<&'static T, RegistryError> {
    let snapshot = SNAPSHOT.load();
    let Some(entry) = snapshot.values.get(module).copied() else {
        return Err(RegistryError::NotRegistered { module });
    };
    let value: AnyValue = entry.value;
    value
        .downcast_ref::<T>()
        .ok_or(RegistryError::TypeMismatch {
            module,
            expected: type_name::<T>(),
            actual: entry.type_name,
        })
}

/// Optionally returns the value registered for `module`, upcast to `T`.
///
/// Reading is lock-free and never fails: missing modules and type mismatches
/// both return `None`.
pub fn get_optional<T: Any + Send + Sync>(module: &'static str) -> Option<&'static T> {
    let snapshot = SNAPSHOT.load();
    let entry = snapshot.values.get(module)?;
    let value: AnyValue = entry.value;
    value.downcast_ref::<T>()
}

/// Reports whether `module` has been registered.
///
/// Reading is lock-free and never fails. Returns `true` for modules registered
/// through [`register`] as well as through [`register_module`].
pub fn module_registered(module: &str) -> bool {
    SNAPSHOT.load().modules.contains(module)
}
