use std::{fmt::Display, io::ErrorKind, path::Path, pin::Pin};

use actix_web::{
    HttpResponse,
    body::{BodyStream, BoxBody, SizedStream},
    http::{StatusCode, header},
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncRead;
use tokio_util::io::ReaderStream;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResponseError {
    pub error: String,
    pub typed_error: Option<TypedResponseError>,
    #[serde(
        rename = "status_code",
        default = "default_error_status",
        serialize_with = "serialize_error_status",
        deserialize_with = "deserialize_error_status"
    )]
    status: StatusCode,
}

fn default_error_status() -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

fn serialize_error_status<S>(status: &StatusCode, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_u16(status.as_u16())
}

fn deserialize_error_status<'de, D>(deserializer: D) -> Result<StatusCode, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let status = u16::deserialize(deserializer)?;
    StatusCode::from_u16(status).map_err(serde::de::Error::custom)
}

impl ResponseError {
    pub fn new(error: impl Display) -> Self {
        let error = error.to_string();
        log::warn!("Response error: {error}");

        Self {
            error,
            typed_error: None,
            status: StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn typed(typed_error: TypedResponseError) -> Self {
        let error = typed_error.to_string();
        log::warn!("Response error: {error}");

        Self {
            error,
            typed_error: Some(typed_error),
            status: StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn set_status(mut self, status: StatusCode) -> Self {
        self.status = status;
        self
    }
}

impl Display for ResponseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl actix_web::ResponseError for ResponseError {
    fn status_code(&self) -> StatusCode {
        self.status
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(self)
    }
}

pub type ResponseResult<T> = Result<T, ResponseError>;

pub type ByteStream =
    Pin<Box<dyn Stream<Item = Result<actix_web::web::Bytes, std::io::Error>> + Send>>;

pub struct ResponseBody {
    pub content_type: Option<String>,
    pub content_length: Option<u64>,
    data: ResponseBodyData,
}

enum ResponseBodyData {
    Bytes(Vec<u8>),
    Stream(ByteStream),
}

impl ResponseBody {
    pub fn empty() -> Self {
        Self::bytes(Vec::new())
    }

    pub fn bytes(bytes: Vec<u8>) -> Self {
        let content_length = Some(bytes.len() as u64);
        Self {
            content_type: None,
            content_length,
            data: ResponseBodyData::Bytes(bytes),
        }
    }

    pub fn from_reader<R>(reader: R) -> Self
    where
        R: AsyncRead + Send + Unpin + 'static,
    {
        Self {
            content_type: None,
            content_length: None,
            data: ResponseBodyData::Stream(Box::pin(ReaderStream::new(reader))),
        }
    }

    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn with_content_length(mut self, content_length: u64) -> Self {
        self.content_length = Some(content_length);
        self
    }

    pub async fn into_bytes(self) -> ResponseResult<Vec<u8>> {
        match self.data {
            ResponseBodyData::Bytes(bytes) => Ok(bytes),
            ResponseBodyData::Stream(mut stream) => {
                use futures::StreamExt;
                let mut out = Vec::new();
                while let Some(chunk) = stream.next().await {
                    out.extend_from_slice(&chunk.map_err(|e| {
                        ResponseError::new(format!("Could not read response body: {e}"))
                    })?);
                }
                Ok(out)
            }
        }
    }

    pub fn into_data(self) -> (Option<String>, Option<u64>, ResponseData) {
        (
            self.content_type,
            self.content_length,
            match self.data {
                ResponseBodyData::Bytes(bytes) => ResponseData::Bytes(bytes),
                ResponseBodyData::Stream(stream) => ResponseData::Stream(stream),
            },
        )
    }
}

pub enum ResponseData {
    Bytes(Vec<u8>),
    Stream(ByteStream),
}

impl From<Vec<u8>> for ResponseBody {
    fn from(value: Vec<u8>) -> Self {
        Self::bytes(value)
    }
}

pub fn raw_body_response(body: ResponseBody) -> HttpResponse<BoxBody> {
    let (content_type, content_length, data) = body.into_data();
    let mut response = match (data, content_length) {
        (ResponseData::Bytes(bytes), _) => HttpResponse::Ok().body(bytes),
        (ResponseData::Stream(stream), Some(content_length)) => {
            HttpResponse::Ok().body(SizedStream::new(content_length, stream))
        }
        (ResponseData::Stream(stream), None) => HttpResponse::Ok().body(BodyStream::new(stream)),
    };
    if let Some(content_type) = content_type {
        if let Ok(value) = header::HeaderValue::from_str(&content_type) {
            response.headers_mut().insert(header::CONTENT_TYPE, value);
        }
    }
    if let Some(content_length) = content_length {
        if let Ok(value) = header::HeaderValue::from_str(&content_length.to_string()) {
            response.headers_mut().insert(header::CONTENT_LENGTH, value);
        }
    }
    response
}

/// Serialize a value into raw response bytes.
pub fn json_bytes<T: serde::Serialize>(value: &T) -> ResponseResult<Vec<u8>> {
    serde_json::to_vec(value)
        .map_err(|e| ResponseError::new(format!("Could not serialize response: {e}")))
}

pub fn json_body<T: serde::Serialize>(value: &T) -> ResponseResult<ResponseBody> {
    Ok(ResponseBody::bytes(json_bytes(value)?).with_content_type("application/json"))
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
