//! What a plugin has to be told in order to be built, so that a program can ask for it without
//! knowing the plugin.
//!
//! A [`Configurable`] states its questions as a [`Schema`] — a list of [`Field`]s, each taking an
//! answer of one [`FieldKind`] and offering a default — and is deserialized from the answers, see
//! [`Config`]. A plugin registers in the [catalog](crate::catalog) with its schema, so that a
//! program reads the questions of a plugin before it is chosen and never names one.

mod range;

use std::{
    any::TypeId,
    fmt::{self, Debug, Formatter},
};

pub use plugin_factory_derive::Configurable;
use range::Narrowing;
pub use range::{DecimalRange, IntegerRange, NumberRange};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{DeserializeOwned, Error as _},
};
use thiserror::Error;

use crate::{
    Plugin,
    catalog::{AnyAxis, Axis},
    compatibility::{self, Fact, Incompatibility},
    config::{self, Config, ConfigError, Path, PluginAnswer, PluginConfig, Value, names},
};

/// Something configured by answering the fields of its [`Schema`]: a plugin, or the composite a
/// program configures plugins into.
///
/// Only derived: for a plugin by [`derive@Plugin`](crate::Plugin), for a composite by
/// [`derive@Configurable`]. Implementing it by hand is not supported.
///
/// It is built by deserializing its answers, which have to answer every field; a field's
/// [default](Field::default_value) is only offered, never filled in. A struct without fields may
/// be a unit struct, which is deserialized from `null` rather than from an empty config. An
/// answer it rejects, e.g. through `#[serde(deserialize_with = ..)]` or a field type's
/// `#[serde(try_from = ..)]`, is reported as [`ConfigError::Rejected`] with the path of the
/// answer.
///
/// A field written as an `Option` is told apart from one answered with nothing even where it is
/// deserialized without its schema, e.g. when loaded: it needs a function deserializing it, so
/// that `serde` rejects it missing, or a `#[serde(default)]` it is read missing as.
///
/// ```compile_fail
/// use plugin_factory::schema::Configurable;
/// use serde::Deserialize;
///
/// #[derive(Deserialize, Configurable)]
/// struct Limits {
///     #[plugin(label = "Cap")]
///     cap: Option<u32>,
/// }
/// ```
///
/// # Examples
/// ```
/// use plugin_factory::schema::Configurable;
/// use serde::Deserialize;
/// use serde_json::json;
///
/// #[derive(Deserialize, Configurable)]
/// struct Limits {
///     #[serde(deserialize_with = "Option::deserialize")]
///     #[plugin(label = "Cap")]
///     cap: Option<u32>,
/// }
///
/// assert!(serde_json::from_value::<Limits>(json!({"cap": null})).is_ok());
/// assert!(serde_json::from_value::<Limits>(json!({})).is_err());
/// ```
pub trait Configurable: Sized + DeserializeOwned + 'static {
    /// Whether it is a unit struct, deserialized from `null`. Set by the derive; not part of the
    /// API.
    #[doc(hidden)]
    const IS_UNIT: bool = false;

    /// What has to be answered in order to build it.
    fn schema() -> Schema;

    /// The plugins held by its fields, in schema order; none by default.
    ///
    /// For a plugin, what they declare is part of what it declares.
    fn plugins(&self) -> Vec<&dyn Plugin> {
        Vec::new()
    }
}

/// A type a field of a derived plugin can have, see [`derive@Plugin`]: what kind of answer it
/// takes.
///
/// Implemented for `bool`, the integer types (the non-zero unsigned ones too) and floating point
/// types, `Box<dyn Trait>` for the trait of a plugin axis, `Option` of any of them, and
/// `Vec<Box<dyn Trait>>` and [`DependencyOrderedSet`]`<dyn Trait>` for lists of plugins: a `Vec`
/// takes an ordered list, a `DependencyOrderedSet` an unordered one. An integer type takes the
/// whole numbers it holds, a floating point type every number. A type that deserializes from one
/// of these answers, such as a newtype checking its value, implements it to be a field, with the
/// range of numbers it takes if it is a number.
pub trait FieldType {
    /// The kind of answer a field of this type takes.
    fn kind() -> FieldKind;

    /// Adds the plugins `self` holds to `plugins`; none by default. Called by the derive; not
    /// part of the API.
    #[doc(hidden)]
    fn plugins<'a>(&'a self, _plugins: &mut Vec<&'a dyn Plugin>) {}
}

impl FieldType for bool {
    fn kind() -> FieldKind {
        FieldKind::Bool
    }
}

/// Implements [`FieldType`] for each of the integer types, taking the whole numbers it holds, as
/// far as an `i64` holds them.
macro_rules! integer_types {
    ($($type:ty),*) => {
        $(
            impl FieldType for $type {
                fn kind() -> FieldKind {
                    FieldKind::Integer(IntegerRange::limits(
                        i64::try_from(<$type>::MIN).unwrap_or(i64::MIN),
                        i64::try_from(<$type>::MAX).unwrap_or(i64::MAX),
                    ))
                }
            }
        )*
    };
}

integer_types!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// Implements [`FieldType`] for each of the non-zero unsigned integer types, taking the whole
/// numbers it holds, at least 1, as far as an `i64` holds them.
macro_rules! non_zero_types {
    ($($type:ty),*) => {
        $(
            impl FieldType for $type {
                fn kind() -> FieldKind {
                    FieldKind::Integer(
                        IntegerRange::limits(
                            0,
                            i64::try_from(<$type>::MAX.get()).unwrap_or(i64::MAX),
                        )
                        .at_least(1),
                    )
                }
            }
        )*
    };
}

non_zero_types!(
    std::num::NonZeroU8,
    std::num::NonZeroU16,
    std::num::NonZeroU32,
    std::num::NonZeroU64,
    std::num::NonZeroUsize
);

impl FieldType for f32 {
    fn kind() -> FieldKind {
        FieldKind::Decimal(DecimalRange::ALL)
    }
}

impl FieldType for f64 {
    fn kind() -> FieldKind {
        FieldKind::Decimal(DecimalRange::ALL)
    }
}

impl<A: Axis + ?Sized> FieldType for Box<A> {
    fn kind() -> FieldKind {
        FieldKind::plugin::<A>()
    }

    fn plugins<'a>(&'a self, plugins: &mut Vec<&'a dyn Plugin>) {
        plugins.push(self.as_ref().as_plugin());
    }
}

impl<T: FieldType> FieldType for Option<T> {
    fn kind() -> FieldKind {
        FieldKind::optional(T::kind())
    }

    fn plugins<'a>(&'a self, plugins: &mut Vec<&'a dyn Plugin>) {
        if let Some(answer) = self {
            answer.plugins(plugins);
        }
    }
}

impl<A: Axis + ?Sized> FieldType for Vec<Box<A>> {
    fn kind() -> FieldKind {
        FieldKind::list::<A>()
    }

    fn plugins<'a>(&'a self, plugins: &mut Vec<&'a dyn Plugin>) {
        for plugin in self {
            plugin.plugins(plugins);
        }
    }
}

impl<A: Axis + ?Sized> FieldType for DependencyOrderedSet<A> {
    fn kind() -> FieldKind {
        FieldKind::set::<A>()
    }

    fn plugins<'a>(&'a self, plugins: &mut Vec<&'a dyn Plugin>) {
        for plugin in self {
            plugin.plugins(plugins);
        }
    }
}

/// A set of plugins of the axis `A`, kept in dependency order: the answer to a field taking an
/// unordered list of plugins that build on each other, such as calculators reading each other's
/// results.
///
/// It upholds two invariants, however it is built — by [`DependencyOrderedSet::new`] or by
/// deserializing it, which is also how a plugin or composite holding one is built from its
/// config and how a saved one is loaded:
///
/// - **Each plugin once.** Two plugins are the same if they are the same plugin, i.e. have the
///   same [id](crate::PluginType::ID), whatever they are configured with, as [`FieldKind::List`]
///   counts them.
/// - **Dependency order.** The plugins come in an order they can run in one after another: each
///   after the plugins providing the facts it requires, see [`compatibility`]. Where the
///   requirements leave the order open, they keep the order they are given in, so an order that
///   is already valid stays as it is, and a saved set comes back in the order it was saved in.
///
/// Plugins that would break either invariant are rejected, see [`DependencyOrderedSetError`].
///
/// It is (de)serialized as the list of its plugins, in dependency order. Iterating it yields them
/// in that order, so a program running the plugins one after another iterates the set.
///
/// # Examples
/// ```
/// use plugin_factory::{
///     Phrase, Plugin, axis,
///     compatibility::{Declaration, Fact},
///     register,
///     schema::{DependencyOrderedSet, DependencyOrderedSetError},
/// };
/// use serde::{Deserialize, Serialize};
/// use serde_json::json;
///
/// /// The fact that the wins are counted.
/// #[derive(Debug)]
/// struct Wins;
///
/// impl Fact for Wins {}
///
/// #[axis]
/// pub trait Metric: Plugin {}
///
/// /// Counts the wins.
/// #[derive(Debug, Serialize, Deserialize, Plugin)]
/// #[plugin(id = "my_crate::win_count", label = "wins", declare_static = Self::declare_static)]
/// struct WinCount;
///
/// impl WinCount {
///     fn declare_static(declaration: &mut Declaration) {
///         declaration.provide(Wins);
///     }
/// }
///
/// #[register]
/// impl Metric for WinCount {}
///
/// /// Sums the wins of the opponents, so it runs after the wins are counted.
/// #[derive(Debug, Serialize, Deserialize, Plugin)]
/// #[plugin(id = "my_crate::buchholz", label = "Buchholz", declare_static = Self::declare_static)]
/// struct Buchholz;
///
/// impl Buchholz {
///     fn declare_static(declaration: &mut Declaration) {
///         declaration.require::<Wins>(Phrase::new("wins", "the wins"));
///     }
/// }
///
/// #[register]
/// impl Metric for Buchholz {}
///
/// # fn main() {
/// let metrics =
///     DependencyOrderedSet::<dyn Metric>::new(vec![Box::new(Buchholz), Box::new(WinCount)])
///         .unwrap();
/// assert_eq!(format!("{:?}", metrics.iter().collect::<Vec<_>>()), "[WinCount, Buchholz]");
///
/// // a saved set is put into dependency order as well
/// let loaded: DependencyOrderedSet<dyn Metric> = serde_json::from_value(json!([
///     {"type": "my_crate::buchholz", "value": null},
///     {"type": "my_crate::win_count", "value": null},
/// ]))
/// .unwrap();
/// assert_eq!(format!("{:?}", loaded.iter().collect::<Vec<_>>()), "[WinCount, Buchholz]");
///
/// assert_eq!(
///     DependencyOrderedSet::<dyn Metric>::new(vec![Box::new(WinCount), Box::new(WinCount)])
///         .err(),
///     Some(DependencyOrderedSetError::Duplicate { position: 1 })
/// );
/// # }
/// ```
pub struct DependencyOrderedSet<A: Axis + ?Sized>(Vec<Box<A>>);

impl<A: Axis + ?Sized> DependencyOrderedSet<A> {
    /// The set of `plugins`, put into dependency order, see [`DependencyOrderedSet`].
    ///
    /// # Errors
    /// Returns [`DependencyOrderedSetError::Duplicate`] if a plugin is the same as one before it,
    /// and [`DependencyOrderedSetError::Cyclic`] if plugins require facts of each other in a
    /// cycle, so that no order lets them run one after another.
    pub fn new(plugins: Vec<Box<A>>) -> Result<Self, DependencyOrderedSetError> {
        let order = Self::order(&plugins)?;
        Ok(Self::arranged(plugins, order))
    }

    /// The order `plugins` run in, as indices into it, see [`Self::new`].
    fn order(plugins: &[Box<A>]) -> Result<Vec<usize>, DependencyOrderedSetError> {
        if let Some(position) = repeated(plugins, |a, b| a.id() == b.id()).next() {
            return Err(DependencyOrderedSetError::Duplicate { position });
        }
        let plugins: Vec<_> = plugins.iter().map(|plugin| plugin.as_plugin()).collect();
        Ok(compatibility::order(&plugins)?)
    }

    /// The set of `plugins` arranged in `order`, which holds every index into them once.
    fn arranged(plugins: Vec<Box<A>>, order: Vec<usize>) -> Self {
        let mut plugins: Vec<_> = plugins.into_iter().map(Some).collect();
        Self(
            order
                .into_iter()
                .map(|index| {
                    plugins[index]
                        .take()
                        .expect("an order holds every index once")
                })
                .collect(),
        )
    }

    /// The plugins, in dependency order.
    pub fn iter(&self) -> std::slice::Iter<'_, Box<A>> {
        self.0.iter()
    }

    /// The plugins, mutably and in dependency order. Only a plugin's state can change through it,
    /// not which plugins the set holds.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut A> {
        self.0.iter_mut().map(|plugin| &mut **plugin)
    }

    /// How many plugins it holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether it holds no plugin.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Writes the list of the plugins, in dependency order.
impl<A: Axis + ?Sized> Serialize for DependencyOrderedSet<A>
where
    Box<A>: Serialize,
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

/// Reads the list of the plugins and builds the set as [`DependencyOrderedSet::new`] does, so
/// that a [`DependencyOrderedSetError`] is a deserialization error.
impl<'de, A: Axis + ?Sized> Deserialize<'de> for DependencyOrderedSet<A>
where
    Box<A>: Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(Vec::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

// written out rather than derived, which would demand `A: Clone` of the trait object
impl<A: Axis + ?Sized> Clone for DependencyOrderedSet<A>
where
    Box<A>: Clone,
{
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<A: Axis + ?Sized> Debug for DependencyOrderedSet<A> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("DependencyOrderedSet")
            .field(&self.0)
            .finish()
    }
}

/// The empty set.
impl<A: Axis + ?Sized> Default for DependencyOrderedSet<A> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

/// Yields the plugins in dependency order.
impl<A: Axis + ?Sized> IntoIterator for DependencyOrderedSet<A> {
    type Item = Box<A>;
    type IntoIter = std::vec::IntoIter<Box<A>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Yields the plugins in dependency order.
impl<'a, A: Axis + ?Sized> IntoIterator for &'a DependencyOrderedSet<A> {
    type Item = &'a Box<A>;
    type IntoIter = std::slice::Iter<'a, Box<A>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Why plugins do not make a [`DependencyOrderedSet`].
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum DependencyOrderedSetError {
    /// The plugin at `position`, in the order given, is the same plugin as one before it.
    #[error("the plugin at position {position} repeats an earlier one, but a set takes each once")]
    Duplicate { position: usize },
    /// The plugins require facts of each other in a cycle, so no order lets them run one after
    /// another.
    #[error(transparent)]
    Cyclic(#[from] Incompatibility),
}

/// Everything a [`Configurable`] has to be told, in the order it is asked in.
///
/// A field the derive leaves out with `#[plugin(skip)]` is not part of it: a config answering
/// such a field is not rejected, but the answer is dropped.
#[derive(Debug, Clone)]
pub struct Schema {
    fields: Vec<Field>,
    skipped: Vec<&'static str>,
}

impl Schema {
    /// A schema asking for nothing. Called by the derive; not part of the API.
    #[doc(hidden)]
    pub const fn new() -> Self {
        Self {
            fields: Vec::new(),
            skipped: Vec::new(),
        }
    }

    /// This schema with `field` asked after the fields it holds already. Called by the derive;
    /// not part of the API.
    #[doc(hidden)]
    #[must_use]
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }

    /// This schema with the field `name` left out, see [`Schema`]. Called by the derive; not part
    /// of the API.
    #[doc(hidden)]
    #[must_use]
    pub fn skip(mut self, name: &'static str) -> Self {
        self.skipped.push(name);
        self
    }

    /// The fields of this schema, in the order they are asked in.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The field named `name`, or [`None`] if the schema has none.
    pub fn field_named(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name() == name)
    }

    /// `config`, the config at `at`, checked against this schema, and so the config of every
    /// plugin answering one of its fields against the schema of that plugin, down the whole tree.
    ///
    /// If `complete`, every field has to be answered, as for building a [`Configurable`];
    /// otherwise a field may be left unanswered. A plugin answer is written as
    /// [`AnyAxis::walk`] writes it. An answer to a field left out of the schema is dropped.
    ///
    /// # Errors
    /// Returns [`ConfigError::UnknownField`] if a config answers a field its schema neither has
    /// nor leaves out, [`ConfigError::WrongKind`] if an answer is not one its field takes,
    /// [`ConfigError::UnknownPlugin`] if a plugin answering a field is not registered for its
    /// axis, [`ConfigError::Duplicate`] if a set gives a plugin twice, and, if `complete`,
    /// [`ConfigError::Unanswered`] if a field is unanswered and [`ConfigError::Duplicate`] if an
    /// ordered list repeats an answer, each with its path from the root.
    pub(crate) fn walk(
        &self,
        config: &Config,
        at: &Path,
        complete: bool,
    ) -> Result<Config, ConfigError> {
        if let Some((answered, _)) = config.answers().find(|(answered, _)| {
            self.field_named(answered).is_none()
                && !self.skipped.iter().any(|skipped| skipped == answered)
        }) {
            return Err(ConfigError::UnknownField {
                path: at.clone().field(answered),
            });
        }
        let mut walked = Config::new();
        for field in self.fields() {
            let path = at.clone().field(field.name());
            let answer = match config.get(field.name()) {
                Some(answer) => answer,
                None if !complete => continue,
                None => return Err(ConfigError::Unanswered { path }),
            };
            walked.set(field.name(), field.kind().walk(answer, &path, complete)?);
        }
        Ok(walked)
    }
}

/// One question a [`Configurable`] asks, i.e. what is answered in a [`Config`] under its name.
///
/// Every field has to be answered, see [`PluginConfig::build`]; its default is what a UI offers
/// as the answer.
#[derive(Debug, Clone)]
pub struct Field {
    name: &'static str,
    label: &'static str,
    description: Option<&'static str>,
    /// What leaving out the answer of an optional field means.
    none: Option<&'static str>,
    kind: FieldKind,
    default: Option<Value>,
    /// The type of the fact whose presence makes the field irrelevant.
    irrelevant_with: Option<fn() -> TypeId>,
    level: Level,
}

/// Who a [`Field`] is for: a UI showing the fields of one level shows every field up to it, so
/// that what an operator of a lower level sees is always part of what one of a higher level sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    /// What anyone setting up a competition decides, e.g. how many rounds are played.
    Basic,
    /// What an operator who knows the formats decides, e.g. what a phase is ranked by.
    #[default]
    Advanced,
    /// What only matters to an operator who wants it a particular way, e.g. how entrants are
    /// dealt to groups.
    Expert,
}

impl Field {
    /// A field answered by an answer of kind `kind`, named `name` and labelled `label`. Called by
    /// the derive; not part of the API.
    #[doc(hidden)]
    pub const fn new(name: &'static str, label: &'static str, kind: FieldKind) -> Self {
        Self {
            name,
            label,
            description: None,
            none: None,
            kind,
            default: None,
            irrelevant_with: None,
            level: Level::Advanced,
        }
    }

    /// This field for operators of `level`, from `#[plugin(level = ..)]`. Called by the derive;
    /// not part of the API.
    #[doc(hidden)]
    #[must_use]
    pub const fn at_level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Who this field is for, [`Level::Advanced`] unless the plugin says otherwise.
    pub fn level(&self) -> Level {
        self.level
    }

    /// This field irrelevant where the composite provides a fact of type `F`, from
    /// `#[plugin(irrelevant_with = F)]`. Called by the derive; not part of the API.
    #[doc(hidden)]
    #[must_use]
    pub const fn made_irrelevant_by<F: Fact>(mut self) -> Self {
        self.irrelevant_with = Some(TypeId::of::<F>);
        self
    }

    /// The type of the fact whose presence in the composite makes this field irrelevant, e.g. the
    /// points for a draw where no match ends in a draw: a UI may leave it out while the composite
    /// provides it, see [`Draft::irrelevant`](crate::draft::Draft::irrelevant). It is answered
    /// all the same.
    pub fn irrelevant_with(&self) -> Option<TypeId> {
        self.irrelevant_with.map(|type_id| type_id())
    }

    /// This field with `description` as the help text of its question. Called by the derive; not
    /// part of the API.
    #[doc(hidden)]
    #[must_use]
    pub const fn described(mut self, description: &'static str) -> Self {
        self.description = Some(description);
        self
    }

    /// This field, an optional one, with `none` as what leaving out its answer means, from
    /// `#[plugin(none = "..")]`. Called by the derive; not part of the API.
    #[doc(hidden)]
    #[must_use]
    pub const fn when_none(mut self, none: &'static str) -> Self {
        self.none = Some(none);
        self
    }

    /// This field with `default` as the answer it offers. Called by the derive; not part of the
    /// API.
    ///
    /// # Panics
    /// If `default` is a number out of the range of the field.
    #[doc(hidden)]
    #[must_use]
    pub fn with_default(mut self, default: impl Into<Value>) -> Self {
        let default = default.into();
        // only a number is checked: walking a plugin would build the schemas of the plugins
        if self.kind.range().is_some()
            && let Err(error) = self
                .kind
                .walk(&default, &Path::ROOT.field(self.name), false)
        {
            panic!("the default of a field does not answer it: {error}");
        }
        self.default = Some(default);
        self
    }

    /// This field taking only the multiples of `multiple_of` among the numbers of its type, from
    /// `#[plugin(multiple_of = ..)]`. Called by the derive before the bounds; not part of the API.
    ///
    /// # Panics
    /// If the field takes no number, or `multiple_of` is not a multiple of what its type takes
    /// multiples of.
    #[doc(hidden)]
    #[must_use]
    pub fn multiple_of(self, multiple_of: f64) -> Self {
        self.narrowed(Narrowing::MultiplesOf(multiple_of))
    }

    /// This field taking only the numbers from `min` on, from `#[plugin(min = ..)]`. Called by the
    /// derive; not part of the API.
    ///
    /// # Panics
    /// If the field takes no number, or `min` is not a number of its range.
    #[doc(hidden)]
    #[must_use]
    pub fn at_least(self, min: f64) -> Self {
        self.narrowed(Narrowing::AtLeast(min))
    }

    /// This field taking only the numbers up to `max`, from `#[plugin(max = ..)]`. Called by the
    /// derive; not part of the API.
    ///
    /// # Panics
    /// If the field takes no number, or `max` is not a number of its range.
    #[doc(hidden)]
    #[must_use]
    pub fn at_most(self, max: f64) -> Self {
        self.narrowed(Narrowing::AtMost(max))
    }

    /// This field with the range of the number it takes narrowed `by` an attribute.
    fn narrowed(mut self, by: Narrowing) -> Self {
        if let Err(reason) = self.kind.narrow(by) {
            panic!(
                "the range of the field {} cannot be narrowed: {reason}",
                self.name
            );
        }
        self
    }

    /// What this field is called in a [`Config`].
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// What an operator answering this field reads.
    pub fn label(&self) -> &'static str {
        self.label
    }

    /// What an operator answering this field reads about what the answer means, if anything.
    pub fn description(&self) -> Option<&'static str> {
        self.description
    }

    /// What leaving out the answer of this field, an optional one, means, as an answer reads,
    /// e.g. `drawn by lot`, if it says.
    pub fn none(&self) -> Option<&'static str> {
        self.none
    }

    /// What kind of answer this field takes.
    pub fn kind(&self) -> &FieldKind {
        &self.kind
    }

    /// The answer this field offers, or [`None`] if it offers none. Offering an answer does not
    /// make the field optional: it is still to be answered.
    pub fn default_value(&self) -> Option<&Value> {
        self.default.as_ref()
    }
}

/// What kind of answer a [`Field`] takes, i.e. which [`Value`]s answer it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    /// Yes or no, answered by [`Value::Bool`].
    Bool,
    /// A whole number of the range, answered by a [`Value::Number`] that fits an `i64`.
    Integer(IntegerRange),
    /// A number of the range, which may have a fractional part, answered by a [`Value::Number`].
    Decimal(DecimalRange),
    /// One plugin of the axis, answered by a [`PluginConfig`] naming a plugin registered for it.
    Plugin(AnyAxis),
    /// Any number of distinct plugins of the axis, answered by a [`Value::Array`] of
    /// [`PluginConfig`]s.
    ///
    /// Unless `ordered`, the list is a set: the order of its plugins means nothing, a
    /// [`DependencyOrderedSet`] puts them into the order they run in when it is built, and a plugin
    /// given twice is rejected with [`ConfigError::Duplicate`], whatever it is configured with. An
    /// ordered list takes a plugin again if it is configured otherwise; given twice with the same
    /// answer, it is an [issue](crate::draft::Draft::issues) of a draft, and rejected when built.
    List { axis: AnyAxis, ordered: bool },
    /// An answer of the kind or nothing, answered by an answer of the kind or by [`Value::Null`].
    ///
    /// Being answered with nothing is being answered. An optional answer of an optional answer is
    /// just an optional answer.
    Optional(Box<FieldKind>),
}

impl FieldKind {
    /// One plugin of the axis `A`.
    pub const fn plugin<A: Axis + ?Sized>() -> Self {
        Self::Plugin(AnyAxis::of::<A>())
    }

    /// Any number of distinct plugins of the axis `A`, in an order that matters.
    pub const fn list<A: Axis + ?Sized>() -> Self {
        Self::List {
            axis: AnyAxis::of::<A>(),
            ordered: true,
        }
    }

    /// Any number of distinct plugins of the axis `A`, in an order that does not matter.
    pub const fn set<A: Axis + ?Sized>() -> Self {
        Self::List {
            axis: AnyAxis::of::<A>(),
            ordered: false,
        }
    }

    /// An answer of the kind `answer` or nothing.
    pub fn optional(answer: Self) -> Self {
        Self::Optional(Box::new(answer))
    }

    /// The axis of the plugins this kind of answer is made of, or [`None`] if it takes no plugin.
    pub fn axis(&self) -> Option<AnyAxis> {
        match self {
            Self::Plugin(axis) | Self::List { axis, .. } => Some(*axis),
            Self::Optional(inner) => inner.axis(),
            Self::Bool | Self::Integer(_) | Self::Decimal(_) => None,
        }
    }

    /// Whether it is a list whose order matters, or an optional one.
    pub(crate) fn is_ordered_list(&self) -> bool {
        match self {
            Self::List { ordered, .. } => *ordered,
            Self::Optional(inner) => inner.is_ordered_list(),
            Self::Bool | Self::Integer(_) | Self::Decimal(_) | Self::Plugin(_) => false,
        }
    }

    /// The range of numbers this kind of answer takes, or [`None`] if it takes no number. That of
    /// an optional number is the range of the number.
    pub fn range(&self) -> Option<NumberRange> {
        match self {
            Self::Integer(range) => Some(NumberRange::Integer(*range)),
            Self::Decimal(range) => Some(NumberRange::Decimal(*range)),
            Self::Optional(inner) => inner.range(),
            Self::Bool | Self::Plugin(_) | Self::List { .. } => None,
        }
    }

    /// Narrows the range of numbers this kind of answer takes `by` an attribute.
    ///
    /// # Errors
    /// Returns why if it takes no number or the range cannot be narrowed.
    fn narrow(&mut self, by: Narrowing) -> Result<(), String> {
        match self {
            Self::Integer(range) => *range = range.narrowed(by)?,
            Self::Decimal(range) => *range = range.narrowed(by)?,
            Self::Optional(inner) => inner.narrow(by)?,
            Self::Bool | Self::Plugin(_) | Self::List { .. } => {
                return Err("it takes no number".to_owned());
            }
        }
        Ok(())
    }

    /// `answer`, the answer at `at`, checked against this kind, with the config of every plugin
    /// in it walked as [`Schema::walk`] walks it.
    ///
    /// # Errors
    /// Returns what [`Schema::walk`] returns.
    pub(crate) fn walk(
        &self,
        answer: &Value,
        at: &Path,
        complete: bool,
    ) -> Result<Value, ConfigError> {
        match (self, answer) {
            (Self::Bool, Value::Bool(_)) | (Self::Optional(_), Value::Null) => Ok(answer.clone()),
            (Self::Integer(range), Value::Number(number)) if number.is_i64() => {
                match number.as_i64() {
                    Some(number) if range.contains(number) => Ok(answer.clone()),
                    _ => Err(ConfigError::OutOfRange {
                        path: at.clone(),
                        allowed: NumberRange::Integer(*range),
                    }),
                }
            }
            (Self::Decimal(range), Value::Number(number)) => match number.as_f64() {
                Some(number) if range.contains(number) => Ok(answer.clone()),
                _ => Err(ConfigError::OutOfRange {
                    path: at.clone(),
                    allowed: NumberRange::Decimal(*range),
                }),
            },
            (Self::Optional(inner), _) => inner.walk(answer, at, complete),
            (Self::List { axis, ordered }, Value::Array(answers)) => {
                let element = Self::Plugin(*axis);
                let walked = answers
                    .iter()
                    .enumerate()
                    .map(|(position, answer)| {
                        element.walk(answer, &at.clone().index(position), complete)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // in a set, a plugin is the same plugin whatever it is configured with; in an
                // ordered list, one configured otherwise is another step, e.g. a criterion
                // ranking by another variant of its metric
                let position = match (*ordered, complete) {
                    (false, _) => repeated(&walked, |a, b| {
                        PluginAnswer::read(a).map(PluginAnswer::id)
                            == PluginAnswer::read(b).map(PluginAnswer::id)
                    })
                    .next(),
                    (true, true) => repeated(&walked, PartialEq::eq).next(),
                    // an issue of the draft, as its answers may still change
                    (true, false) => None,
                };
                if let Some(position) = position {
                    return Err(ConfigError::Duplicate {
                        path: at.clone().index(position),
                    });
                }
                Ok(Value::Array(walked))
            }
            (Self::Plugin(axis), _) => match PluginConfig::from_answer(answer) {
                Some(plugin) => axis.walk(&plugin, at, complete),
                None => Err(self.wrong_kind(answer, at)),
            },
            _ => Err(self.wrong_kind(answer, at)),
        }
    }

    /// The error of `answer`, the answer at `at`, not being of this kind.
    fn wrong_kind(&self, answer: &Value, at: &Path) -> ConfigError {
        ConfigError::WrongKind {
            path: at.clone(),
            expected: self.name(),
            found: config::name_of(answer),
        }
    }

    /// What this kind of answer is called in an error message.
    fn name(&self) -> &'static str {
        match self {
            Self::Bool => names::BOOL,
            Self::Integer(_) => names::INTEGER,
            Self::Decimal(_) => names::DECIMAL,
            Self::Plugin(_) => names::PLUGIN,
            Self::List { .. } => names::LIST,
            Self::Optional(_) => "an optional answer",
        }
    }
}

/// The positions of those of `items` that are the same as one before them, as `same` compares
/// them.
pub(crate) fn repeated<T>(
    items: &[T],
    same: impl Fn(&T, &T) -> bool,
) -> impl Iterator<Item = usize> {
    (1..items.len()).filter(move |&position| {
        items[..position]
            .iter()
            .any(|earlier| same(earlier, &items[position]))
    })
}

#[cfg(test)]
mod tests;
