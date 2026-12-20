//! Typed values shared by headless sessions and native controls.
use crate::Type;
use serde::de::DeserializeOwned;
use serde_json::Value as Json;

mod sealed {
    pub trait Sealed {}
    impl Sealed for f64 {}
    impl Sealed for String {}
    impl Sealed for bool {}
}

/// A scalar accepted by a custom control. Implemented for `String`, `f64` and `bool`.
pub trait ControlValue: sealed::Sealed + Into<Json> + DeserializeOwned + 'static {
    /// The corresponding OpenUI value type.
    const TYPE: &'static Type;
}

impl ControlValue for String {
    const TYPE: &'static Type = &Type::String;
}
impl ControlValue for f64 {
    const TYPE: &'static Type = &Type::Number;
}
impl ControlValue for bool {
    const TYPE: &'static Type = &Type::Boolean;
}

/// A reactive handle to one mounted custom control. Capture it in the
/// widget's bindings and handlers. Writes follow the same rules as native inputs.
#[cfg(feature = "native")]
pub struct ControlHandle<T> {
    renderer: crate::Renderer,
    key: crate::mount::Key,
    marker: std::marker::PhantomData<T>,
}

#[cfg(feature = "native")]
impl<T> Copy for ControlHandle<T> {}

#[cfg(feature = "native")]
impl<T> Clone for ControlHandle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[cfg(feature = "native")]
impl<T: ControlValue> ControlHandle<T> {
    pub(crate) fn new(renderer: crate::Renderer, key: crate::mount::Key) -> Self {
        Self {
            renderer,
            key,
            marker: std::marker::PhantomData,
        }
    }

    /// Current literal, binding or edited value. Missing or mistyped values yield None.
    pub fn value(self) -> Option<T> {
        self.renderer.with(|s| {
            let field = s.mount.fields.get(&self.key)?;
            serde_json::from_value(field.value.clone()).ok()
        })
    }

    /// True when this occurrence is inactive or no longer mounted.
    pub fn disabled(self) -> bool {
        self.renderer
            .with(|s| !s.active() || !s.mount.fields.contains_key(&self.key))
    }

    /// Validation feedback after a submit attempt.
    pub fn error(self) -> Option<String> {
        self.renderer
            .with(|s| s.mount.fields.get(&self.key)?.error.clone())
    }

    /// Write a value, returning false for stale, inactive or invalid writes.
    #[must_use]
    pub fn set(self, value: T) -> bool {
        self.renderer.update(|s| s.set_control_at(self.key, value))
    }
}
