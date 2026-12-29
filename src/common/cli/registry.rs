use std::{
    collections::HashMap,
    ffi::OsString,
    future::Future,
    marker::PhantomData,
    pin::Pin,
    sync::{Arc, OnceLock},
};

use actix_web::{HttpRequest, HttpResponse, Responder, web};
use clap::{Arg, ArgMatches, Command, FromArgMatches};
use futures::StreamExt;
use serde::{
    Serialize,
    de::{
        self, DeserializeOwned, DeserializeSeed, Deserializer as SerdeDeserializer,
        IntoDeserializer, MapAccess, SeqAccess, Visitor, value::Error as DeError,
    },
};
use tokio::io::AsyncReadExt;
use tokio_util::io::StreamReader;

use super::{
    EnvKey, Kind, Plan, Target, args::ScheduleArgs as ArgsSchedule, body::Body, get, post,
    schedule_from_after,
};
use crate::common::{
    command::{CommandAfter, ResponseCommand},
    response::{ResponseBody, ResponseError, ResponseResult, raw_body_response},
};

/// Parsed path arguments, keyed by the path segment names declared by scopes.
pub type PathMap = HashMap<&'static str, String>;

/// Statically typed path arguments owned by a module and constructed on the
/// module's own `Path` type.
pub trait PathArgs: Clone + Send + Sync + 'static {
    fn from_path_args(args: &PathMap) -> ResponseResult<Self>;
}

impl PathArgs for () {
    fn from_path_args(_args: &PathMap) -> ResponseResult<Self> {
        Ok(())
    }
}

pub fn required_path(args: &PathMap, name: &'static str) -> ResponseResult<String> {
    args.get(name)
        .cloned()
        .ok_or_else(|| ResponseError::new(format!("Missing path argument {name}.")))
}

#[derive(Clone, Debug, Default, clap::Args, serde::Deserialize, serde::Serialize)]
pub struct NoQuery {}

/// Query arguments: shared by CLI flags and HTTP query parameters, and
/// automatically converted back into CLI argv when HTTP calls the wrapper.
pub trait EndpointQuery:
    clap::Args + FromArgMatches + Serialize + DeserializeOwned + Send + Sync + 'static
{
    fn from_cli(matches: &ArgMatches) -> ResponseResult<Self> {
        <Self as FromArgMatches>::from_arg_matches(matches)
            .map_err(|e| ResponseError::new(e.to_string()))
    }

    fn from_http(req: &HttpRequest) -> ResponseResult<Self> {
        Self::deserialize(FormMap::parse(req.query_string()))
            .map_err(|e| ResponseError::new(e.to_string()))
    }

    fn to_cli(&self) -> Vec<OsString> {
        let Ok(value) = serde_json::to_value(self) else {
            return Vec::new();
        };
        let command = <Self as clap::Args>::augment_args(Command::new("xnode-manager"));
        let mut args = Vec::new();
        let mut positionals = Vec::new();

        for arg in command.get_arguments() {
            let id = arg.get_id().as_str();
            let Some(field) = value.get(id).or_else(|| value.get(id.replace('-', "_"))) else {
                continue;
            };
            if field.is_null() {
                continue;
            }

            if let Some(long) = arg.get_long() {
                match field {
                    serde_json::Value::Bool(true) => args.push(OsString::from(format!("--{long}"))),
                    serde_json::Value::Bool(false) => {}
                    serde_json::Value::Array(items) => {
                        for item in items {
                            args.push(OsString::from(format!("--{long}={}", scalar(item))));
                        }
                    }
                    other => args.push(OsString::from(format!("--{long}={}", scalar(other)))),
                }
            } else if let Some(short) = arg.get_short() {
                match field {
                    serde_json::Value::Bool(true) => args.push(OsString::from(format!("-{short}"))),
                    serde_json::Value::Bool(false) => {}
                    serde_json::Value::Array(items) => {
                        for item in items {
                            args.push(OsString::from(format!("-{short}{}", scalar(item))));
                        }
                    }
                    other => args.push(OsString::from(format!("-{short}={}", scalar(other)))),
                }
            } else {
                match field {
                    serde_json::Value::Array(items) => {
                        positionals.extend(items.iter().map(scalar));
                    }
                    other => positionals.push(scalar(other)),
                }
            }
        }

        if !positionals.is_empty() {
            args.push(OsString::from("--"));
            args.extend(positionals.into_iter().map(OsString::from));
        }
        args
    }
}

impl<T> EndpointQuery for T where
    T: clap::Args + FromArgMatches + Serialize + DeserializeOwned + Send + Sync + 'static
{
}

fn scalar(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Form-encoded query deserialization that supports repeated keys as
/// sequences (e.g. `?send=a&send=b`), alongside string-to-primitive
/// coercion for booleans, numbers and enum variants.
struct FormMap {
    entries: Vec<(String, Vec<String>)>,
}

impl FormMap {
    fn parse(query: &str) -> Self {
        let mut entries: Vec<(String, Vec<String>)> = Vec::new();
        for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
            let key = key.into_owned();
            let value = value.into_owned();
            if let Some((_, values)) = entries.iter_mut().find(|(existing, _)| *existing == key) {
                values.push(value);
            } else {
                entries.push((key, vec![value]));
            }
        }
        Self { entries }
    }
}

struct FormMapAccess {
    iter: std::vec::IntoIter<(String, Vec<String>)>,
    value: Option<Vec<String>>,
}

impl<'de> MapAccess<'de> for FormMapAccess {
    type Error = DeError;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        match self.iter.next() {
            Some((key, values)) => {
                self.value = Some(values);
                seed.deserialize(key.into_deserializer()).map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        let values = self
            .value
            .take()
            .ok_or_else(|| de::Error::custom("missing query value"))?;
        seed.deserialize(FormValue(values))
    }
}

impl<'de> SerdeDeserializer<'de> for FormMap {
    type Error = DeError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_map(FormMapAccess {
            iter: self.entries.into_iter(),
            value: None,
        })
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_some(self)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf seq tuple tuple_struct map struct enum identifier unit
        unit_struct newtype_struct ignored_any
    }
}

macro_rules! parse_number {
    ($method:ident, $visit:ident, $ty:ty) => {
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.0
                .parse::<$ty>()
                .map_err(|e| de::Error::custom(e.to_string()))
                .and_then(|value| visitor.$visit(value))
        }
    };
}

macro_rules! scalar_method {
    ($method:ident) => {
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.into_scalar()?.$method(visitor)
        }
    };
}

struct FormSeq(std::vec::IntoIter<String>);

impl<'de> SeqAccess<'de> for FormSeq {
    type Error = DeError;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        match self.0.next() {
            Some(value) => seed.deserialize(FormScalar(value)).map(Some),
            None => Ok(None),
        }
    }
}

struct FormScalar(String);

impl<'de> SerdeDeserializer<'de> for FormScalar {
    type Error = DeError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_string(self.0)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_enum(self.0.into_deserializer())
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0.as_str() {
            "true" => visitor.visit_bool(true),
            "false" => visitor.visit_bool(false),
            other => Err(de::Error::custom(format!("invalid boolean {other}"))),
        }
    }

    parse_number!(deserialize_i8, visit_i8, i8);
    parse_number!(deserialize_i16, visit_i16, i16);
    parse_number!(deserialize_i32, visit_i32, i32);
    parse_number!(deserialize_i64, visit_i64, i64);
    parse_number!(deserialize_i128, visit_i128, i128);
    parse_number!(deserialize_u8, visit_u8, u8);
    parse_number!(deserialize_u16, visit_u16, u16);
    parse_number!(deserialize_u32, visit_u32, u32);
    parse_number!(deserialize_u64, visit_u64, u64);
    parse_number!(deserialize_u128, visit_u128, u128);
    parse_number!(deserialize_f32, visit_f32, f32);
    parse_number!(deserialize_f64, visit_f64, f64);

    serde::forward_to_deserialize_any! {
        char str string bytes byte_buf option seq tuple tuple_struct map struct
        identifier unit unit_struct newtype_struct ignored_any
    }
}

struct FormValue(Vec<String>);

impl FormValue {
    fn into_scalar(self) -> Result<FormScalar, DeError> {
        let mut values = self.0.into_iter();
        match (values.next(), values.next()) {
            (Some(value), None) => Ok(FormScalar(value)),
            _ => Err(de::Error::custom("expected a single query value")),
        }
    }
}

impl<'de> SerdeDeserializer<'de> for FormValue {
    type Error = DeError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.0.len() == 1 {
            FormScalar(self.0.into_iter().next().unwrap()).deserialize_any(visitor)
        } else {
            visitor.visit_seq(FormSeq(self.0.into_iter()))
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_some(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_seq(FormSeq(self.0.into_iter()))
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_seq(FormSeq(self.0.into_iter()))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        let value = self
            .0
            .into_iter()
            .next()
            .ok_or_else(|| de::Error::custom("missing query value"))?;
        visitor.visit_enum(value.into_deserializer())
    }

    scalar_method!(deserialize_bool);
    scalar_method!(deserialize_i8);
    scalar_method!(deserialize_i16);
    scalar_method!(deserialize_i32);
    scalar_method!(deserialize_i64);
    scalar_method!(deserialize_i128);
    scalar_method!(deserialize_u8);
    scalar_method!(deserialize_u16);
    scalar_method!(deserialize_u32);
    scalar_method!(deserialize_u64);
    scalar_method!(deserialize_u128);
    scalar_method!(deserialize_f32);
    scalar_method!(deserialize_f64);

    serde::forward_to_deserialize_any! {
        char str string bytes byte_buf tuple_struct map struct identifier unit
        unit_struct newtype_struct ignored_any
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    None,
    Json,
    Stream,
}

impl BodyKind {
    pub fn has_body(self) -> bool {
        self != BodyKind::None
    }
}

pub trait EndpointBody: 'static {
    const KIND: BodyKind;

    /// Optional scheduling options read from an HTTP JSON body (CommandOptions).
    fn schedule(&self) -> ArgsSchedule {
        ArgsSchedule::default()
    }

    fn read_cli() -> impl Future<Output = ResponseResult<Self>>
    where
        Self: Sized;

    fn read_http(
        req: &HttpRequest,
        payload: web::Payload,
    ) -> impl Future<Output = ResponseResult<Self>>
    where
        Self: Sized;

    fn into_body(self) -> ResponseResult<Body>;
}

pub struct NoBody;

impl EndpointBody for NoBody {
    const KIND: BodyKind = BodyKind::None;

    async fn read_cli() -> ResponseResult<Self> {
        Ok(Self)
    }

    async fn read_http(_req: &HttpRequest, _payload: web::Payload) -> ResponseResult<Self> {
        Ok(Self)
    }

    fn into_body(self) -> ResponseResult<Body> {
        Ok(Body::None)
    }
}

#[derive(serde::Deserialize)]
struct JsonEnvelope<T> {
    #[serde(flatten)]
    data: T,
    #[serde(default)]
    after: Option<CommandAfter>,
}

pub struct JsonBody<T>(pub T, Option<CommandAfter>);

impl<T> EndpointBody for JsonBody<T>
where
    T: DeserializeOwned + Serialize + Send + 'static,
{
    const KIND: BodyKind = BodyKind::Json;

    fn schedule(&self) -> ArgsSchedule {
        schedule_from_after(self.1.clone())
    }

    async fn read_cli() -> ResponseResult<Self> {
        let mut bytes = Vec::new();
        tokio::io::stdin()
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| ResponseError::new(format!("Could not read stdin: {e}")))?;
        let envelope: JsonEnvelope<T> = serde_json::from_slice(&bytes)
            .map_err(|e| ResponseError::new(format!("Could not parse stdin JSON: {e}")))?;
        Ok(Self(envelope.data, envelope.after))
    }

    async fn read_http(_req: &HttpRequest, mut payload: web::Payload) -> ResponseResult<Self> {
        let mut bytes = web::BytesMut::new();
        while let Some(chunk) = payload.next().await {
            let chunk = chunk.map_err(|e| ResponseError::new(e.to_string()))?;
            bytes.extend_from_slice(&chunk);
        }
        let envelope: JsonEnvelope<T> = serde_json::from_slice(&bytes)
            .map_err(|e| ResponseError::new(format!("Could not parse request JSON: {e}")))?;
        Ok(Self(envelope.data, envelope.after))
    }

    fn into_body(self) -> ResponseResult<Body> {
        let bytes = serde_json::to_vec(&self.0)
            .map_err(|e| ResponseError::new(format!("Could not serialize body: {e}")))?;
        Ok(Body::Bytes(bytes))
    }
}

pub struct OptionsBody(Option<CommandAfter>);

impl EndpointBody for OptionsBody {
    const KIND: BodyKind = BodyKind::None;

    fn schedule(&self) -> ArgsSchedule {
        schedule_from_after(self.0.clone())
    }

    async fn read_cli() -> ResponseResult<Self> {
        Ok(Self(None))
    }

    async fn read_http(_req: &HttpRequest, mut payload: web::Payload) -> ResponseResult<Self> {
        let mut bytes = web::BytesMut::new();
        while let Some(chunk) = payload.next().await {
            let chunk = chunk.map_err(|e| ResponseError::new(e.to_string()))?;
            bytes.extend_from_slice(&chunk);
        }
        if bytes.is_empty() {
            return Ok(Self(None));
        }
        let options: crate::common::command::CommandOptions = serde_json::from_slice(&bytes)
            .map_err(|e| ResponseError::new(format!("Could not parse request JSON: {e}")))?;
        Ok(Self(options.after))
    }

    fn into_body(self) -> ResponseResult<Body> {
        Ok(Body::None)
    }
}

pub struct StreamBody(pub Body);

impl EndpointBody for StreamBody {
    const KIND: BodyKind = BodyKind::Stream;

    async fn read_cli() -> ResponseResult<Self> {
        Ok(Self(Body::Stream(Box::pin(tokio::io::stdin()))))
    }

    async fn read_http(_req: &HttpRequest, payload: web::Payload) -> ResponseResult<Self> {
        let stream = payload.map(|chunk| {
            chunk.map_err(|e| std::io::Error::other(format!("Could not read request body: {e}")))
        });
        Ok(Self(Body::Stream(Box::pin(StreamReader::new(stream)))))
    }

    fn into_body(self) -> ResponseResult<Body> {
        Ok(self.0)
    }
}

/// Registration token generated by `#[get("name")]` / `#[post("name")]` on a
/// handler function. All endpoint metadata lives on the function itself.
pub trait EndpointDef: Send + Sync + 'static {
    type Path: PathArgs;
    type Query: EndpointQuery;
    type Body: EndpointBody;

    const NAME: &'static str;
    const KIND: Kind;
    const ENVS: &'static [EnvKey] = &[];

    fn execute(
        path: Self::Path,
        query: Self::Query,
        body: Self::Body,
    ) -> impl Future<Output = ResponseResult<ResponseBody>>;
}

#[derive(Clone)]
enum Segment {
    Literal(&'static str),
    ParamPattern(&'static str, &'static str),
}

impl Segment {
    fn http_pattern(&self) -> String {
        match self {
            Segment::Literal(name) => format!("/{name}"),
            Segment::ParamPattern(name, pattern) => format!("/{{{name}:{pattern}}}"),
        }
    }
}

#[derive(Clone)]
enum TargetSpec {
    Concrete(Target),
    FromPath(&'static str),
}

impl TargetSpec {
    fn resolve(&self, path_map: &PathMap) -> ResponseResult<Target> {
        match self {
            TargetSpec::Concrete(target) => Ok(target.clone()),
            TargetSpec::FromPath(name) => Ok(Target::Container(required_path(path_map, name)?)),
        }
    }
}

type BoxFuture = Pin<Box<dyn Future<Output = ResponseResult<ResponseBody>>>>;
type EndpointDispatch = fn(&PathMap, &ArgMatches) -> ResponseResult<BoxFuture>;

struct CliRoute {
    segments: Vec<Segment>,
    kind: Kind,
    target: TargetSpec,
    envs: Vec<EnvKey>,
    body: bool,
    dispatch: EndpointDispatch,
}

pub struct Route {
    pub plan: Plan,
    future: BoxFuture,
}

impl Route {
    pub fn dispatch(self) -> BoxFuture {
        self.future
    }
}

struct RegistryData {
    command: Command,
    routes: Vec<CliRoute>,
}

static REGISTRY: OnceLock<RegistryData> = OnceLock::new();

fn registry() -> &'static RegistryData {
    REGISTRY.get_or_init(|| {
        let mut command = Command::new("xnode-manager")
            .version(env!("CARGO_PKG_VERSION"))
            .about("Configure and monitor your Xnode")
            .disable_help_flag(true)
            .disable_help_subcommand(true);
        for arg in <ArgsSchedule as clap::Args>::augment_args(Command::new("xnode-manager"))
            .get_arguments()
        {
            command = command.arg(arg.clone());
        }
        command = command
            .arg(
                Arg::new("help")
                    .long("help")
                    .global(true)
                    .action(clap::ArgAction::Help),
            )
            .arg(
                Arg::new("runner")
                    .long("runner")
                    .global(true)
                    .hide(true)
                    .action(clap::ArgAction::SetTrue),
            );

        let mut routes = Vec::new();
        crate::Registry::register(&mut Scope::<()>::new(&mut command, None, &mut routes));
        RegistryData { command, routes }
    })
}

/// Builder for one CLI/HTTP scope. `Path` is the statically typed path
/// arguments of this scope, defined and exported by the owning module.
pub struct Scope<'a, Path: PathArgs> {
    cli: &'a mut Command,
    http: Option<&'a mut web::ServiceConfig>,
    routes: &'a mut Vec<CliRoute>,
    segments: Vec<Segment>,
    envs: Vec<EnvKey>,
    target: TargetSpec,
    _path: PhantomData<fn() -> Path>,
}

impl<'a, Path: PathArgs> Scope<'a, Path> {
    fn new(
        cli: &'a mut Command,
        http: Option<&'a mut web::ServiceConfig>,
        routes: &'a mut Vec<CliRoute>,
    ) -> Self {
        Self {
            cli,
            http,
            routes,
            segments: Vec::new(),
            envs: Vec::new(),
            target: TargetSpec::Concrete(Target::Host),
            _path: PhantomData,
        }
    }

    /// Add an environment variable inherited by all endpoints and submodules.
    pub fn env(&mut self, env: EnvKey) -> &mut Self {
        if !self.envs.contains(&env) {
            self.envs.push(env);
        }
        self
    }

    /// Override the target for this scope and all of its descendants.
    pub fn target(&mut self, target: Target) -> &mut Self {
        self.target = TargetSpec::Concrete(target);
        self
    }

    /// Run this scope (and its descendants) in the container named by the
    /// given path parameter.
    pub fn container_target(&mut self, name: &'static str) -> &mut Self {
        assert!(
            self.segments.iter().any(
                |segment| matches!(segment, Segment::ParamPattern(param, _) if *param == name)
            ),
            "container target {name} is not a path parameter of this scope"
        );
        self.target = TargetSpec::FromPath(name);
        self
    }

    /// Register an endpoint. The name, method, path, query and body types all
    /// come from the handler's `#[get]` / `#[post]` definition.
    pub fn endpoint<E>(&mut self, _endpoint: E) -> &mut Self
    where
        E: EndpointDef<Path = Path>,
    {
        let mut segments = self.segments.clone();
        if !E::NAME.is_empty() {
            segments.push(Segment::Literal(E::NAME));
        }

        if E::NAME.is_empty() {
            *self.cli = <E::Query as clap::Args>::augment_args(std::mem::take(self.cli));
        } else {
            let command = <E::Query as clap::Args>::augment_args(Command::new(E::NAME));
            *self.cli = std::mem::take(self.cli).subcommand(command);
        }

        let mut envs = self.envs.clone();
        envs.extend_from_slice(E::ENVS);

        self.routes.push(CliRoute {
            segments: segments.clone(),
            kind: E::KIND,
            target: self.target.clone(),
            envs,
            body: E::Body::KIND.has_body(),
            dispatch: |path_map, matches| {
                let path = E::Path::from_path_args(path_map)?;
                let query = E::Query::from_cli(matches)?;
                let future = async move {
                    let body = E::Body::read_cli().await?;
                    E::execute(path, query, body).await
                };
                Ok(Box::pin(future))
            },
        });

        if let Some(http) = self.http.as_deref_mut() {
            let http_path = segments
                .iter()
                .map(Segment::http_pattern)
                .collect::<String>();
            let prefix = Arc::new(segments);
            let handler = move |req: HttpRequest, payload: web::Payload| {
                let prefix = Arc::clone(&prefix);
                async move { http_endpoint::<E>(req, payload, prefix).await }
            };
            let route = match E::KIND {
                Kind::Get => web::get().to(handler),
                Kind::Post => web::post().to(handler),
            };
            http.service(web::resource(http_path).route(route));
        }

        self
    }

    /// Register a named subscope (CLI subcommand and HTTP path segment).
    pub fn scope(&mut self, name: &'static str, register: fn(&mut Scope<Path>)) -> &mut Self {
        let mut segments = self.segments.clone();
        segments.push(Segment::Literal(name));

        let mut command = Command::new(name);
        register(&mut Scope {
            cli: &mut command,
            http: self.http.as_deref_mut(),
            routes: self.routes,
            segments,
            envs: self.envs.clone(),
            target: self.target.clone(),
            _path: PhantomData,
        });
        *self.cli = std::mem::take(self.cli).subcommand(command);

        self
    }

    /// Register a path-parameter subscope. It adds a positional argument to
    /// the current CLI command and a `{name}` segment to the HTTP path, and
    /// hands the child module its own statically typed `ChildPath`.
    pub fn path_scope<ChildPath: PathArgs>(
        &mut self,
        name: &'static str,
        register: fn(&mut Scope<ChildPath>),
    ) -> &mut Self {
        self.path_param(name, "[^/]*", register)
    }

    /// Like `path_scope`, with an explicit HTTP path pattern (e.g. a regex).
    pub fn path_scope_pattern<ChildPath: PathArgs>(
        &mut self,
        name: &'static str,
        pattern: &'static str,
        register: fn(&mut Scope<ChildPath>),
    ) -> &mut Self {
        self.path_param::<ChildPath>(name, pattern, register)
    }

    /// Add a path parameter to the current CLI command (and HTTP path) without
    /// introducing a new literal segment. Used when a named subscope already
    /// supplies the literal segment.
    pub fn path_param<ChildPath: PathArgs>(
        &mut self,
        name: &'static str,
        pattern: &'static str,
        register: fn(&mut Scope<ChildPath>),
    ) -> &mut Self {
        *self.cli = std::mem::take(self.cli).arg(Arg::new(name).allow_hyphen_values(true));

        let mut segments = self.segments.clone();
        segments.push(Segment::ParamPattern(name, pattern));

        let envs = self.envs.clone();
        let target = self.target.clone();
        let cli = &mut *self.cli;
        let http = self.http.as_deref_mut();
        let routes = &mut *self.routes;

        register(&mut Scope {
            cli,
            http,
            routes,
            segments,
            envs,
            target,
            _path: PhantomData,
        });
        self
    }
}

async fn http_endpoint<E>(
    req: HttpRequest,
    payload: web::Payload,
    segments: Arc<Vec<Segment>>,
) -> ResponseResult<HttpResponse>
where
    E: EndpointDef,
{
    let mut path_map = PathMap::new();
    for segment in segments.iter() {
        if let Segment::ParamPattern(name, _) = segment
            && let Some(value) = req.match_info().get(name)
        {
            path_map.insert(*name, value.to_string());
        }
    }

    let query = E::Query::from_http(&req)?;
    let unit_id = url::form_urlencoded::parse(req.query_string().as_bytes())
        .find(|(key, _)| key == "unit_id")
        .map(|(_, value)| value.into_owned());
    let body = E::Body::read_http(&req, payload).await?;

    let mut argv: Vec<OsString> = Vec::new();
    for segment in segments.iter() {
        match segment {
            Segment::Literal(name) => argv.push(OsString::from(name)),
            Segment::ParamPattern(name, _) => {
                argv.push(OsString::from(required_path(&path_map, name)?));
            }
        }
    }
    argv.extend(query.to_cli());

    match E::KIND {
        Kind::Get => {
            if unit_id.is_some() {
                return Err(ResponseError::new(
                    "Scheduling options are only available on POST commands.",
                ));
            }
            let response = get(argv).await?;
            Ok(raw_body_response(response).respond_to(&req))
        }
        Kind::Post => {
            let mut schedule = body.schedule();
            schedule.unit_id = unit_id;
            let id = post(body.into_body()?, argv, schedule).await?;
            Ok(HttpResponse::Ok().json(ResponseCommand { id }))
        }
    }
}

/// Root module registration tree. Each module calls `register` on its direct
/// handlers and submodules.
pub trait CliRegistry {
    fn register(scope: &mut Scope<()>);
}

pub fn parse(args: &[OsString]) -> Result<ArgMatches, clap::Error> {
    registry().command.clone().try_get_matches_from(args)
}

pub fn resolve_route(matches: &ArgMatches) -> ResponseResult<Option<Route>> {
    for route in &registry().routes {
        if let Some((path_map, endpoint_matches)) = match_route(&route.segments, matches) {
            let future = (route.dispatch)(&path_map, endpoint_matches)?;
            let plan = Plan {
                kind: route.kind,
                target: route.target.resolve(&path_map)?,
                envs: route.envs.clone(),
                body: route.body,
                after_unit: Vec::new(),
                after_unit_success: Vec::new(),
                after_timestamp: None,
                unit_id: None,
            };
            return Ok(Some(Route { plan, future }));
        }
    }
    Ok(None)
}

fn match_route<'a>(
    segments: &[Segment],
    mut matches: &'a ArgMatches,
) -> Option<(PathMap, &'a ArgMatches)> {
    let mut path_map = PathMap::new();
    for segment in segments {
        match segment {
            Segment::Literal(name) => {
                if matches.subcommand_name() != Some(*name) {
                    return None;
                }
                let (_, child) = matches.subcommand()?;
                matches = child;
            }
            Segment::ParamPattern(name, _) => {
                if let Some(value) = matches.get_one::<String>(name) {
                    path_map.insert(*name, value.clone());
                }
            }
        }
    }
    if matches.subcommand_name().is_some() {
        return None;
    }
    Some((path_map, matches))
}

/// Initialize the CLI registry once before spawning workers.
pub fn init() {
    let _ = registry();
}

/// Run module initialization hooks (e.g. container preparation).
pub async fn init_modules() -> ResponseResult<()> {
    crate::container::Module::init().await
}

/// Register all HTTP routes from the same module tree as the CLI.
pub fn configure_modules(cfg: &mut web::ServiceConfig) {
    let mut command = Command::new("xnode-manager");
    let mut routes = Vec::new();
    crate::Registry::register(&mut Scope::<()>::new(&mut command, Some(cfg), &mut routes));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::transfer::backup::models::{Compression, SendQuery};
    use serde::Deserialize;

    #[test]
    fn form_query_supports_repeated_keys_and_coercion() {
        let query =
            "send=-foo&send=bar&common=baz&receive=-dest&compression=zstd&compression_level=3";
        let parsed: SendQuery = SendQuery::deserialize(FormMap::parse(query)).unwrap();
        assert_eq!(parsed.send, vec!["-foo", "bar"]);
        assert_eq!(parsed.common, vec!["baz"]);
        assert_eq!(parsed.receive, "-dest");
        assert!(matches!(parsed.compression, Some(Compression::Zstd)));
        assert_eq!(parsed.compression_level, Some(3));

        let mut cli: Vec<OsString> = [
            "xnode-manager",
            "container",
            "my-container",
            "transfer",
            "backup",
            "send",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        cli.extend(parsed.to_cli());
        assert!(parse(&cli).is_ok());
    }
}
