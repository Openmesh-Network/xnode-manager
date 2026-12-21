use std::{fmt::Display, io::ErrorKind, path::Path, pin::Pin};

use actix_web::{
    HttpResponse, Responder,
    body::{BodyStream, BoxBody, MessageBody},
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncRead;
use tokio_util::io::ReaderStream;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResponseError {
    pub error: String,
    pub typed_error: Option<TypedResponseError>,
}

impl ResponseError {
    pub fn new(error: impl Display) -> Self {
        let error = error.to_string();
        log::warn!("Response error: {error}");

        Self {
            error,
            typed_error: None,
        }
    }

    pub fn typed(typed_error: TypedResponseError) -> Self {
        let error = typed_error.to_string();
        log::warn!("Response error: {error}");

        Self {
            error,
            typed_error: Some(typed_error),
        }
    }
}

impl Display for ResponseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl actix_web::ResponseError for ResponseError {
    fn error_response(&self) -> HttpResponse {
        HttpResponse::InternalServerError().json(self)
    }
}

pub type ResponseResult<T> = Result<T, ResponseError>;

pub type ByteStream =
    Pin<Box<dyn Stream<Item = Result<actix_web::web::Bytes, std::io::Error>> + Send>>;

pub enum ResponseBody {
    Bytes(Vec<u8>),
    Stream(ByteStream),
}

impl ResponseBody {
    pub fn empty() -> Self {
        Self::Bytes(Vec::new())
    }

    pub fn from_reader<R>(reader: R) -> Self
    where
        R: AsyncRead + Send + Unpin + 'static,
    {
        Self::Stream(Box::pin(ReaderStream::new(reader)))
    }
}

impl From<Vec<u8>> for ResponseBody {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}

pub fn json_response<T: serde::Serialize>(body: T) -> impl Responder {
    HttpResponse::Ok().json(body)
}

pub fn raw_response<T: MessageBody + 'static>(body: T) -> impl Responder {
    HttpResponse::Ok().body(body)
}

pub fn raw_body_response(body: ResponseBody) -> HttpResponse<BoxBody> {
    match body {
        ResponseBody::Bytes(bytes) => HttpResponse::Ok().body(bytes),
        ResponseBody::Stream(stream) => HttpResponse::Ok().body(BodyStream::new(stream)),
    }
}

/// Serialize a value into raw response bytes. Callers decide whether those
/// bytes are sent with `raw_response`; responses are never double-JSON-encoded.
pub fn json_bytes<T: serde::Serialize>(value: &T) -> ResponseResult<Vec<u8>> {
    serde_json::to_vec(value)
        .map_err(|e| ResponseError::new(format!("Could not serialize response: {e}")))
}

pub fn json_body<T: serde::Serialize>(value: &T) -> ResponseResult<ResponseBody> {
    Ok(ResponseBody::Bytes(json_bytes(value)?))
}

pub fn command_response(id: String) -> impl Responder {
    json_response(crate::common::command::ResponseCommand { id })
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum TypedResponseError {
    PathNotFound { path: String },
}

impl Display for TypedResponseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                TypedResponseError::PathNotFound { path } => format!("Could not find path {path}."),
            }
        )
    }
}

impl TypedResponseError {
    pub fn from_io(error: &std::io::Error, path: impl AsRef<Path>) -> Option<Self> {
        match error.kind() {
            ErrorKind::NotFound => Some(TypedResponseError::PathNotFound {
                path: path.as_ref().to_string_lossy().to_string(),
            }),
            _ => None,
        }
    }
}
