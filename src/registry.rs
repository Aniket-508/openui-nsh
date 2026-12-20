#[cfg(feature = "native")]
use crate::mount::Key;
use crate::{ComponentDef, Param, Type, catalog};
#[cfg(feature = "native")]
use nsh_base::theme;
#[cfg(feature = "native")]
use nsh_core::prelude::*;
use openui_lang::library::{is_builtin, is_reserved};
#[cfg(feature = "native")]
use openui_lang::{Element, Value, library::Component};
use serde_json::Value as Json;
use std::sync::{Arc, LazyLock};

#[cfg(feature = "native")]
type Draw = dyn Fn(Props<'_>, crate::Renderer) -> AnyElement + Send + Sync;

/// Collect custom definitions before compiling the parser and slot rules once.
#[derive(Default, Clone)]
pub struct LibraryBuilder {
    custom: Vec<ComponentDef>,
    controls: std::collections::HashMap<String, &'static Type>,
    #[cfg(feature = "native")]
    views: indexmap::IndexMap<String, Arc<Draw>>,
}

struct Registry {
    // Only catalogs built here have the ordered definitions needed to extend them.
    builder: Option<LibraryBuilder>,
    spec: Json,
    parser: Arc<openui_lang::Library>,
    slots: catalog::Slots,
}

/// The built-in native components plus application-specific NSH views. Clones
/// share an immutable snapshot until registration, so existing renderers never change.
#[derive(Clone)]
pub struct Library(Arc<Registry>);

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("id", &self.id())
            .field("version", &self.version())
            .field("components", &self.0.parser.components.len())
            .finish()
    }
}

impl Default for Library {
    fn default() -> Self {
        static DEFAULT: LazyLock<Library> = LazyLock::new(|| {
            let (spec, parser) = &*catalog::CATALOG;
            Library(Arc::new(Registry {
                builder: Some(LibraryBuilder::default()),
                spec: spec.clone(),
                parser: parser.clone(),
                slots: catalog::Slots::compile(parser),
            }))
        });
        DEFAULT.clone()
    }
}

/// Wrap a library read from a LibrarySpec elsewhere, such as the official
/// conformance library. Its components parse and validate as declared; only
/// names that match a built-in component get a native view. Its functions are
/// not run: a call evaluates to null with a `runtime-error`.
impl From<openui_lang::Library> for Library {
    fn from(mut parser: openui_lang::Library) -> Self {
        let hash = schema_hash(
            parser
                .components
                .values()
                .map(|c| (c.signature.as_str(), c.description.as_str())),
        );
        parser.id = catalog::ID.into();
        parser.version = format!("{}+{hash:016x}", catalog::VERSION);
        let mut spec = parser.spec.to_json();
        spec["id"] = Json::from(parser.id.as_str());
        spec["version"] = Json::from(parser.version.as_str());
        Library(Arc::new(Registry {
            builder: None,
            spec,
            slots: catalog::Slots::compile(&parser),
            parser: Arc::new(parser),
        }))
    }
}

/// A stable schema fingerprint (FNV-1a) distinguishes saved replies across apps.
/// It hashes the ordered component signatures, not closures or randomized map hashes.
fn schema_hash<'a>(components: impl Iterator<Item = (&'a str, &'a str)>) -> u64 {
    components
        .flat_map(|(signature, description)| [signature, description])
        .flat_map(|text| text.bytes().chain([0]))
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}

/// Why a component could not be registered.
#[derive(Debug, thiserror::Error)]
pub enum RegistrationError {
    /// An imported LibrarySpec cannot be extended with native definitions.
    #[error("cannot register a component on an imported LibrarySpec")]
    Imported,
    /// The name is not an uppercase identifier, is reserved, or is already defined.
    #[error("invalid component name `{0}`: {1}")]
    Name(String, &'static str),
    /// A parameter is not a plain data property a custom view can read.
    #[error("invalid custom parameter `{0}`: {1}")]
    Parameter(String, &'static str),
}

#[cfg(feature = "native")]
/// Borrowed values for one occurrence, including optional property defaults.
#[derive(Clone, Copy, Debug)]
pub struct Props<'a> {
    element: &'a Element,
    definition: &'a Component,
    key: Key,
}

#[cfg(feature = "native")]
impl<'a> Props<'a> {
    /// The evaluated property, else its declared default. `None` while a
    /// streamed argument has not arrived yet.
    pub fn get(&self, name: &str) -> Option<&'a Value> {
        self.element
            .props
            .get(name)
            .filter(|value| !value.is_null())
            .or_else(|| {
                self.definition
                    .params
                    .iter()
                    .find(|p| p.name == name)?
                    .default
                    .as_ref()
            })
    }

    /// Empty for missing or non-string values, including incomplete streams.
    pub fn string(&self, name: &str) -> &'a str {
        self.get(name).and_then(Value::as_str).unwrap_or_default()
    }

    /// Stable occurrence key, also the NSH `test_id` of this view.
    pub fn key(&self) -> String {
        self.key.id()
    }

    /// The statement the occurrence was written as, if it has one.
    pub fn statement(&self) -> Option<&'a str> {
        self.element.statement.as_deref()
    }
}

impl Library {
    /// Begin a batch of registrations on top of the default catalog.
    pub fn builder() -> LibraryBuilder {
        LibraryBuilder::default()
    }

    /// Continue building from this snapshot. Imported specs lack native definitions.
    pub fn to_builder(&self) -> Result<LibraryBuilder, RegistrationError> {
        self.0.builder.clone().ok_or(RegistrationError::Imported)
    }

    #[cfg(feature = "native")]
    /// Register a model-callable leaf in Stack, Card and TabItem content.
    /// Parameter order is positional. A failed registration leaves the library intact.
    ///
    /// `view` runs again whenever the occurrence's evaluated props change, so it
    /// should only build elements. Style it with [`nsh_base::theme`] to follow the app.
    ///
    /// ```
    /// use openui_nsh::{ComponentDef, Library, Param, Type, nsh_core::prelude::*};
    ///
    /// let mut library = Library::default();
    /// let badge = ComponentDef::new("Badge", "A short status label.")
    ///     .param(Param::required("label", Type::String));
    /// library
    ///     .register(badge, |props| text(props.string("label").to_owned()))
    ///     .unwrap();
    /// assert!(library.spec()["components"]["Badge"]["signature"] == "Badge(label: string)");
    /// ```
    pub fn register<E: IntoElement>(
        &mut self,
        def: ComponentDef,
        view: impl Fn(Props<'_>) -> E + Send + Sync + 'static,
    ) -> Result<(), RegistrationError> {
        let mut builder = self.to_builder()?;
        builder.register(def, view)?;
        *self = builder.build();
        Ok(())
    }

    /// Register a form control with signature `Name(name, value?, rules?)`.
    /// The value can bind to a variable. Use the handle inside NSH callbacks.
    ///
    /// ```
    /// use openui_nsh::{Library, nsh_core::prelude::*, nsh_base::button};
    /// let mut library = Library::default();
    /// library.register_control::<f64, _>("Rating", "Rate from 1 to 5", |_, rating| {
    ///     button().disabled(move || rating.disabled())
    ///         .child(text(move || format!("Rating {}", rating.value().unwrap_or(0.0))))
    ///         .on_press(move || {
    ///             let next = rating.value().unwrap_or(0.0) % 5.0 + 1.0;
    ///             let _ = rating.set(next);
    ///         })
    /// }).unwrap();
    /// ```
    #[cfg(feature = "native")]
    pub fn register_control<T: crate::ControlValue, E: IntoElement>(
        &mut self,
        name: &str,
        description: &str,
        view: impl Fn(Props<'_>, crate::ControlHandle<T>) -> E + Send + Sync + 'static,
    ) -> Result<(), RegistrationError> {
        let mut builder = self.to_builder()?;
        builder.register_control(name, description, view)?;
        *self = builder.build();
        Ok(())
    }

    pub(crate) fn control_type(&self, name: &str) -> Option<&'static Type> {
        self.0.builder.as_ref()?.controls.get(name).copied()
    }

    /// The LibrarySpec id, shared by every library.
    pub fn id(&self) -> &str {
        &self.0.parser.id
    }

    /// The catalog version, suffixed with a schema hash once views are registered.
    /// Stored messages only load into a library with the same version.
    pub fn version(&self) -> &str {
        &self.0.parser.version
    }
    pub(crate) fn identity(&self) -> String {
        format!("{}@{}", self.id(), self.version())
    }

    /// Ordered LibrarySpec for the model prompt, including registered views.
    /// The parser reads this very spec.
    pub fn spec(&self) -> Json {
        self.0.spec.clone()
    }

    /// Borrow the ordered spec without cloning it, e.g. for serialization.
    pub fn spec_ref(&self) -> &Json {
        &self.0.spec
    }

    pub(crate) fn parser(&self) -> &Arc<openui_lang::Library> {
        &self.0.parser
    }

    pub(crate) fn accepts(&self, parent: &str, slot: &str, child: &str) -> bool {
        self.0.slots.accepts(parent, slot, child)
    }

    #[cfg(feature = "native")]
    pub(crate) fn draw(
        &self,
        element: &Element,
        key: Key,
        renderer: crate::Renderer,
    ) -> Option<AnyElement> {
        let draw = self.0.builder.as_ref()?.views.get(&element.name)?;
        let definition = self.0.parser.component(&element.name)?;
        let props = Props {
            element,
            definition,
            key,
        };
        // Generated content must not crash the host, including a view that panics.
        Some(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw(props, renderer)))
                .unwrap_or_else(|_| {
                    text(format!("{} failed to render", element.name))
                        .text_sm()
                        .text_color(|| theme().destructive)
                        .into_element()
                }),
        )
    }
}

impl LibraryBuilder {
    /// Add a data component for schema export and headless evaluation.
    pub fn define(&mut self, def: ComponentDef) -> Result<(), RegistrationError> {
        self.check_name(def.name())?;
        validate(def.params())?;
        self.custom.push(def);
        Ok(())
    }

    fn check_name(&self, name: &str) -> Result<(), RegistrationError> {
        let invalid = |why| Err(RegistrationError::Name(name.to_owned(), why));
        if !is_identifier(name) || !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return invalid("expected an identifier starting with an uppercase letter");
        }
        if is_builtin(name) || is_reserved(name) || name == "ActionExpression" {
            return invalid("reserved by OpenUI Lang");
        }
        if catalog::Kind::from_name(name).is_some() || self.custom.iter().any(|d| d.name() == name)
        {
            return invalid("already defined");
        }
        Ok(())
    }

    /// Define a typed form control for schema export or headless use.
    pub fn define_control<T: crate::ControlValue>(
        &mut self,
        name: &str,
        description: &str,
    ) -> Result<(), RegistrationError> {
        self.check_name(name)?;
        let def = ComponentDef::new(name, description)
            .param(Param::required("name", Type::String))
            .param(Param::optional("value", T::TYPE.clone()).bindable())
            .param(catalog::rules());
        self.controls.insert(name.to_owned(), T::TYPE);
        self.custom.push(def);
        Ok(())
    }

    /// Register a typed native control in this batch.
    #[cfg(feature = "native")]
    pub fn register_control<T: crate::ControlValue, E: IntoElement>(
        &mut self,
        name: &str,
        description: &str,
        view: impl Fn(Props<'_>, crate::ControlHandle<T>) -> E + Send + Sync + 'static,
    ) -> Result<(), RegistrationError> {
        self.define_control::<T>(name, description)?;
        self.views.insert(
            name.to_owned(),
            Arc::new(move |props, r| {
                view(props, crate::ControlHandle::new(r, props.key)).into_element()
            }),
        );
        Ok(())
    }

    /// Register a native view without rebuilding the parser until [`Self::build`].
    #[cfg(feature = "native")]
    pub fn register<E: IntoElement>(
        &mut self,
        def: ComponentDef,
        view: impl Fn(Props<'_>) -> E + Send + Sync + 'static,
    ) -> Result<(), RegistrationError> {
        let name = def.name().to_owned();
        self.define(def)?;
        self.views
            .insert(name, Arc::new(move |props, _| view(props).into_element()));
        Ok(())
    }

    /// Freeze one reusable snapshot with the same ABI as sequential registration.
    pub fn build(self) -> Library {
        if self.custom.is_empty() {
            return Library::default();
        }
        let defs = catalog::build(&self.custom);
        let signatures: Vec<_> = defs.iter().map(ComponentDef::signature).collect();
        let hash = schema_hash(
            signatures
                .iter()
                .zip(&defs)
                .map(|(signature, def)| (signature.as_str(), def.description())),
        );
        let version = format!("{}+{hash:016x}", catalog::VERSION);
        let spec = catalog::export(&defs, catalog::ID, &version);
        let parser = Arc::new(catalog::parser(&spec));
        Library(Arc::new(Registry {
            builder: Some(self),
            spec,
            slots: catalog::Slots::compile(&parser),
            parser,
        }))
    }
}

fn is_identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .enumerate()
            .all(|(i, c)| c.is_ascii_alphabetic() || c == b'_' || (i > 0 && c.is_ascii_digit()))
}

fn validate(params: &[Param]) -> Result<(), RegistrationError> {
    let mut optional = false;
    for (i, p) in params.iter().enumerate() {
        let invalid = |why| RegistrationError::Parameter(p.name().to_owned(), why);
        if !is_identifier(p.name()) || params[..i].iter().any(|other| other.name() == p.name()) {
            return Err(invalid("expected a unique identifier"));
        }
        if optional && p.is_required() {
            return Err(invalid("required parameters must precede optional ones"));
        }
        optional |= !p.is_required();
        if p.is_bindable() || !supported(p.ty()) {
            return Err(invalid("expected a non-binding data property"));
        }
        if p.default_value().is_some_and(|v| !matches_value(p.ty(), v)) {
            return Err(invalid("default does not match the declared type"));
        }
    }
    Ok(())
}

fn supported(ty: &Type) -> bool {
    match ty {
        Type::String | Type::Boolean | Type::Number => true,
        Type::Enum(values) => !values.is_empty() && values.iter().all(Json::is_string),
        Type::List(item) => supported(item),
        Type::Object(fields) => validate(fields).is_ok(),
        Type::Union(types) => !types.is_empty() && types.iter().all(supported),
        _ => false,
    }
}

pub(crate) fn matches_value(ty: &Type, value: &Json) -> bool {
    match ty {
        Type::String => value.is_string(),
        Type::Boolean => value.is_boolean(),
        Type::Number => value.as_f64().is_some_and(f64::is_finite),
        Type::Enum(values) => values.contains(value),
        Type::List(item) => value
            .as_array()
            .is_some_and(|a| a.iter().all(|v| matches_value(item, v))),
        Type::Object(fields) => value.as_object().is_some_and(|obj| {
            fields.iter().all(|p| {
                obj.get(p.name())
                    .map_or(!p.is_required(), |v| matches_value(p.ty(), v))
            })
        }),
        Type::Union(types) => types.iter().any(|ty| matches_value(ty, value)),
        _ => false,
    }
}
