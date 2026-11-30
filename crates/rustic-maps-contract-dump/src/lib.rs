//! The machine-readable model of the frozen UniFFI contract.
//!
//! The contract-sync gates need to know what the contract declares: the
//! namespace, the interfaces and their constructors and methods, the
//! dictionaries, the enums and the errors, each with its arguments, return
//! types, `[Async]` markers and `Throws=` markers. Reading that from the UDL
//! text by hand duplicated a grammar and drifted from UniFFI's own reading of
//! the same file.
//!
//! This crate parses the UDL once with `uniffi_udl`, the real reader the
//! binding crate compiles the contract with, and maps the resulting metadata
//! into a small, stable, ordered JSON document. The committed dumps under
//! `platform/contract/` are that document; the Rust and browser gates compare
//! against them instead of slicing the UDL text.
//!
//! Docstrings are deliberately excluded: the model describes the API shape,
//! not its prose, so editing documentation never rewrites a dump.

use anyhow::{Result, bail};
use serde::Serialize;
use uniffi_meta::{
    DefaultValueMetadata, EnumMetadata, EnumShape, FnMetadata, LiteralMetadata, Metadata,
    MetadataGroup, ObjectImpl, RecordMetadata, Type, VariantMetadata,
};

/// The schema version of the emitted document. Bump it when the shape of any
/// record below changes in a way a consumer must notice.
pub const SCHEMA_VERSION: u32 = 1;

/// The JSON document describing one UDL contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContractModel {
    /// The version of this document's shape.
    pub schema_version: u32,
    /// The contract namespace, for example `rustic_maps`.
    pub namespace: String,
    /// Namespace-level functions, ordered by name.
    pub functions: Vec<FunctionModel>,
    /// Interfaces and callback interfaces, ordered by name.
    pub interfaces: Vec<InterfaceModel>,
    /// Dictionaries, ordered by name.
    pub dictionaries: Vec<DictionaryModel>,
    /// Non-error enums, ordered by name.
    pub enums: Vec<EnumModel>,
    /// Error enums, ordered by name.
    pub errors: Vec<EnumModel>,
}

/// A namespace function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FunctionModel {
    /// The callable's name in the generated bindings.
    pub name: String,
    /// Whether the UDL marks the call `[Async]`.
    pub is_async: bool,
    /// The positional arguments, in declaration order.
    pub arguments: Vec<ArgumentModel>,
    /// The return type, or `null` for a `void` call.
    pub returns: Option<TypeModel>,
    /// The type the call throws, or `null` when it throws nothing.
    pub throws: Option<TypeModel>,
}

/// A constructor on an interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConstructorModel {
    /// The constructor name; `new` is the primary constructor.
    pub name: String,
    /// Whether the constructor is asynchronous.
    pub is_async: bool,
    /// The positional arguments, in declaration order.
    pub arguments: Vec<ArgumentModel>,
    /// The type the constructor throws, or `null`.
    pub throws: Option<TypeModel>,
}

/// An argument or a dictionary field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArgumentModel {
    /// The argument name.
    pub name: String,
    /// The argument type.
    #[serde(rename = "type")]
    pub ty: TypeModel,
    /// The declared default, or `null` when the member declares none.
    pub default: Option<DefaultModel>,
}

/// An interface, trait or callback interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterfaceModel {
    /// The interface name.
    pub name: String,
    /// How the interface is implemented: `struct`, `trait` or
    /// `callback_trait`.
    pub implementation: String,
    /// Constructors, ordered by name.
    pub constructors: Vec<ConstructorModel>,
    /// Methods, ordered by name.
    pub methods: Vec<FunctionModel>,
}

/// A dictionary (UniFFI record).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DictionaryModel {
    /// The dictionary name.
    pub name: String,
    /// The fields, in declaration order.
    pub fields: Vec<ArgumentModel>,
}

/// An enum or an error, with its variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnumModel {
    /// The enum or error name.
    pub name: String,
    /// The variants, in declaration order.
    pub variants: Vec<VariantModel>,
}

/// One variant of an enum or error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VariantModel {
    /// The variant name.
    pub name: String,
    /// The variant's associated fields, in declaration order.
    pub fields: Vec<ArgumentModel>,
}

/// A type as the contract expresses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TypeModel {
    /// `u8`
    #[serde(rename = "uint8")]
    UInt8,
    /// `i8`
    #[serde(rename = "int8")]
    Int8,
    /// `u16`
    #[serde(rename = "uint16")]
    UInt16,
    /// `i16`
    #[serde(rename = "int16")]
    Int16,
    /// `u32`
    #[serde(rename = "uint32")]
    UInt32,
    /// `i32`
    #[serde(rename = "int32")]
    Int32,
    /// `u64`
    #[serde(rename = "uint64")]
    UInt64,
    /// `i64`
    #[serde(rename = "int64")]
    Int64,
    /// `f32`
    Float32,
    /// `f64`
    Float64,
    /// `boolean`
    Boolean,
    /// `string`
    String,
    /// `bytes`
    Bytes,
    /// `timestamp`
    Timestamp,
    /// `duration`
    Duration,
    /// An interface type.
    Object {
        /// The interface name.
        name: String,
        /// The interface implementation kind.
        implementation: String,
    },
    /// A dictionary type.
    Record {
        /// The dictionary name.
        name: String,
    },
    /// An enum type.
    Enum {
        /// The enum name.
        name: String,
    },
    /// A callback-interface type.
    CallbackInterface {
        /// The callback-interface name.
        name: String,
    },
    /// `T?`
    Optional {
        /// The wrapped type.
        inner_type: Box<TypeModel>,
    },
    /// `sequence<T>`
    Sequence {
        /// The element type.
        inner_type: Box<TypeModel>,
    },
    /// `record<K, V>`
    Map {
        /// The key type.
        key_type: Box<TypeModel>,
        /// The value type.
        value_type: Box<TypeModel>,
    },
    /// A named custom type over a builtin.
    Custom {
        /// The custom type name.
        name: String,
        /// The underlying type.
        builtin_type: Box<TypeModel>,
    },
}

/// A declared default value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DefaultModel {
    /// The default is unspecified.
    Unspecified,
    /// An explicit `null`.
    Null,
    /// An explicit empty sequence.
    EmptySequence,
    /// An explicit empty map.
    EmptyMap,
    /// A boolean literal.
    Boolean { value: bool },
    /// A string literal.
    String { value: String },
    /// A signed integer literal.
    Integer { value: i64 },
    /// An unsigned integer literal.
    Unsigned { value: u64 },
    /// A floating-point literal, kept as written in the UDL.
    Float { value: String },
    /// An enum variant literal.
    Enum { variant: String },
    /// A `Some(...)` literal.
    Some { inner: Box<DefaultModel> },
}

/// Parses `udl` with the real UniFFI reader under `crate_name`.
pub fn parse_contract(udl: &str, crate_name: &str) -> Result<ContractModel> {
    let group = uniffi_udl::parse_udl(udl, crate_name)?;
    model_from_group(group)
}

/// Parses `udl` and returns the model with one interface removed, together
/// with the constructors and methods it owns. Used to express the WebAssembly
/// split: the browser contract is the frozen contract without the native
/// surface interface.
pub fn parse_contract_without_interface(
    udl: &str,
    crate_name: &str,
    interface_name: &str,
) -> Result<ContractModel> {
    let mut model = parse_contract(udl, crate_name)?;
    let before = model.interfaces.len();
    model
        .interfaces
        .retain(|interface| interface.name != interface_name);
    if model.interfaces.len() == before {
        bail!("the contract does not declare an interface named `{interface_name}`");
    }
    Ok(model)
}

/// Serializes `udl` to the canonical pretty JSON document, with a trailing
/// newline. Two runs over the same input always produce the same bytes.
pub fn contract_json(udl: &str, crate_name: &str) -> Result<String> {
    to_json(&parse_contract(udl, crate_name)?)
}

/// Serializes the model with one interface removed, matching
/// [`parse_contract_without_interface`].
pub fn contract_json_without_interface(
    udl: &str,
    crate_name: &str,
    interface_name: &str,
) -> Result<String> {
    to_json(&parse_contract_without_interface(
        udl,
        crate_name,
        interface_name,
    )?)
}

/// Serializes a model to the canonical pretty JSON document.
pub fn to_json(model: &ContractModel) -> Result<String> {
    let mut document = serde_json::to_string_pretty(model)?;
    document.push('\n');
    Ok(document)
}

fn model_from_group(group: MetadataGroup) -> Result<ContractModel> {
    let namespace = group.namespace.name;
    let mut functions = Vec::new();
    let mut interfaces = Vec::new();
    let mut dictionaries = Vec::new();
    let mut enums = Vec::new();
    let mut errors = Vec::new();

    for item in group.items {
        match item {
            Metadata::Func(metadata) => functions.push(function_model(&metadata)),
            Metadata::Object(metadata) => interfaces.push(InterfaceModel {
                name: metadata.name,
                implementation: implementation_name(metadata.imp).to_string(),
                constructors: Vec::new(),
                methods: Vec::new(),
            }),
            Metadata::CallbackInterface(metadata) => interfaces.push(InterfaceModel {
                name: metadata.name,
                implementation: "callback".to_string(),
                constructors: Vec::new(),
                methods: Vec::new(),
            }),
            Metadata::Constructor(metadata) => {
                let interface = find_interface(&mut interfaces, &metadata.self_name)?;
                interface.constructors.push(ConstructorModel {
                    name: metadata.name,
                    is_async: metadata.is_async,
                    arguments: argument_models(&metadata.inputs),
                    throws: metadata.throws.as_ref().map(TypeModel::from),
                });
            }
            Metadata::Method(metadata) => {
                let interface = find_interface(&mut interfaces, &metadata.self_name)?;
                interface.methods.push(function_model_from_parts(
                    metadata.name,
                    metadata.is_async,
                    &metadata.inputs,
                    metadata.return_type.as_ref(),
                    metadata.throws.as_ref(),
                ));
            }
            Metadata::TraitMethod(metadata) => {
                let interface = find_interface(&mut interfaces, &metadata.trait_name)?;
                interface.methods.push(function_model_from_parts(
                    metadata.name,
                    metadata.is_async,
                    &metadata.inputs,
                    metadata.return_type.as_ref(),
                    metadata.throws.as_ref(),
                ));
            }
            Metadata::Record(metadata) => dictionaries.push(dictionary_model(&metadata)),
            Metadata::Enum(metadata) => match metadata.shape {
                EnumShape::Enum => enums.push(enum_model(&metadata)),
                EnumShape::Error { .. } => errors.push(enum_model(&metadata)),
            },
            other => bail!(
                "the contract carries an item the dump does not model; extend the producer: {other:?}"
            ),
        }
    }

    sort_by_name(&mut functions, |item| &item.name);
    interfaces.sort_by(|left, right| left.name.cmp(&right.name));
    dictionaries.sort_by(|left, right| left.name.cmp(&right.name));
    enums.sort_by(|left, right| left.name.cmp(&right.name));
    errors.sort_by(|left, right| left.name.cmp(&right.name));
    for interface in &mut interfaces {
        interface
            .constructors
            .sort_by(|left, right| left.name.cmp(&right.name));
        interface
            .methods
            .sort_by(|left, right| left.name.cmp(&right.name));
    }

    Ok(ContractModel {
        schema_version: SCHEMA_VERSION,
        namespace,
        functions,
        interfaces,
        dictionaries,
        enums,
        errors,
    })
}

fn function_model(metadata: &FnMetadata) -> FunctionModel {
    function_model_from_parts(
        metadata.name.clone(),
        metadata.is_async,
        &metadata.inputs,
        metadata.return_type.as_ref(),
        metadata.throws.as_ref(),
    )
}

fn function_model_from_parts(
    name: String,
    is_async: bool,
    inputs: &[uniffi_meta::FnParamMetadata],
    return_type: Option<&Type>,
    throws: Option<&Type>,
) -> FunctionModel {
    FunctionModel {
        name,
        is_async,
        arguments: argument_models(inputs),
        returns: return_type.map(TypeModel::from),
        throws: throws.map(TypeModel::from),
    }
}

fn dictionary_model(metadata: &RecordMetadata) -> DictionaryModel {
    DictionaryModel {
        name: metadata.name.clone(),
        fields: metadata
            .fields
            .iter()
            .map(|field| ArgumentModel {
                name: field.name.clone(),
                ty: TypeModel::from(&field.ty),
                default: field.default.as_ref().map(DefaultModel::from),
            })
            .collect(),
    }
}

fn enum_model(metadata: &EnumMetadata) -> EnumModel {
    EnumModel {
        name: metadata.name.clone(),
        variants: metadata.variants.iter().map(variant_model).collect(),
    }
}

fn variant_model(metadata: &VariantMetadata) -> VariantModel {
    VariantModel {
        name: metadata.name.clone(),
        fields: metadata
            .fields
            .iter()
            .map(|field| ArgumentModel {
                name: field.name.clone(),
                ty: TypeModel::from(&field.ty),
                default: field.default.as_ref().map(DefaultModel::from),
            })
            .collect(),
    }
}

fn argument_models(inputs: &[uniffi_meta::FnParamMetadata]) -> Vec<ArgumentModel> {
    inputs
        .iter()
        .map(|input| ArgumentModel {
            name: input.name.clone(),
            ty: TypeModel::from(&input.ty),
            default: input.default.as_ref().map(DefaultModel::from),
        })
        .collect()
}

fn find_interface<'model>(
    interfaces: &'model mut [InterfaceModel],
    name: &str,
) -> Result<&'model mut InterfaceModel> {
    interfaces
        .iter_mut()
        .find(|interface| interface.name == name)
        .ok_or_else(|| {
            anyhow::anyhow!("the contract binds a member to undeclared interface `{name}`")
        })
}

fn implementation_name(implementation: ObjectImpl) -> &'static str {
    match implementation {
        ObjectImpl::Struct => "struct",
        ObjectImpl::Trait => "trait",
        ObjectImpl::CallbackTrait => "callback_trait",
    }
}

fn sort_by_name<T>(items: &mut [T], name: impl Fn(&T) -> &str) {
    items.sort_by(|left, right| name(left).cmp(name(right)));
}

impl From<&Type> for TypeModel {
    fn from(ty: &Type) -> Self {
        match ty {
            Type::UInt8 => TypeModel::UInt8,
            Type::Int8 => TypeModel::Int8,
            Type::UInt16 => TypeModel::UInt16,
            Type::Int16 => TypeModel::Int16,
            Type::UInt32 => TypeModel::UInt32,
            Type::Int32 => TypeModel::Int32,
            Type::UInt64 => TypeModel::UInt64,
            Type::Int64 => TypeModel::Int64,
            Type::Float32 => TypeModel::Float32,
            Type::Float64 => TypeModel::Float64,
            Type::Boolean => TypeModel::Boolean,
            Type::String => TypeModel::String,
            Type::Bytes => TypeModel::Bytes,
            Type::Timestamp => TypeModel::Timestamp,
            Type::Duration => TypeModel::Duration,
            Type::Object { name, imp, .. } => TypeModel::Object {
                name: name.clone(),
                implementation: implementation_name(*imp).to_string(),
            },
            Type::Record { name, .. } => TypeModel::Record { name: name.clone() },
            Type::Enum { name, .. } => TypeModel::Enum { name: name.clone() },
            Type::CallbackInterface { name, .. } => {
                TypeModel::CallbackInterface { name: name.clone() }
            }
            Type::Optional { inner_type } => TypeModel::Optional {
                inner_type: Box::new(TypeModel::from(inner_type.as_ref())),
            },
            Type::Sequence { inner_type } => TypeModel::Sequence {
                inner_type: Box::new(TypeModel::from(inner_type.as_ref())),
            },
            Type::Map {
                key_type,
                value_type,
            } => TypeModel::Map {
                key_type: Box::new(TypeModel::from(key_type.as_ref())),
                value_type: Box::new(TypeModel::from(value_type.as_ref())),
            },
            Type::Custom { name, builtin, .. } => TypeModel::Custom {
                name: name.clone(),
                builtin_type: Box::new(TypeModel::from(builtin.as_ref())),
            },
        }
    }
}

impl DefaultModel {
    fn from_literal(literal: &LiteralMetadata) -> Self {
        match literal {
            LiteralMetadata::Boolean(value) => DefaultModel::Boolean { value: *value },
            LiteralMetadata::String(value) => DefaultModel::String {
                value: value.clone(),
            },
            LiteralMetadata::UInt(value, _, _) => DefaultModel::Unsigned { value: *value },
            LiteralMetadata::Int(value, _, _) => DefaultModel::Integer { value: *value },
            LiteralMetadata::Float(value, _) => DefaultModel::Float {
                value: value.clone(),
            },
            LiteralMetadata::Enum(variant, _) => DefaultModel::Enum {
                variant: variant.clone(),
            },
            LiteralMetadata::EmptySequence => DefaultModel::EmptySequence,
            LiteralMetadata::EmptyMap => DefaultModel::EmptyMap,
            LiteralMetadata::None => DefaultModel::Null,
            LiteralMetadata::Some { inner } => DefaultModel::Some {
                inner: Box::new(DefaultModel::from(inner.as_ref())),
            },
        }
    }
}

impl From<&DefaultValueMetadata> for DefaultModel {
    fn from(default: &DefaultValueMetadata) -> Self {
        match default {
            DefaultValueMetadata::Default => DefaultModel::Unspecified,
            DefaultValueMetadata::Literal(literal) => DefaultModel::from_literal(literal),
        }
    }
}
