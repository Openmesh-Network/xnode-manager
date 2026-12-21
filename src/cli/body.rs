use std::pin::Pin;
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::common::response::{ResponseError, ResponseResult};

pub enum Body {
    None,
    Bytes(Vec<u8>),
    Stream(Pin<Box<dyn AsyncRead + Unpin>>),
}

impl Body {
    pub async fn into_bytes(self) -> ResponseResult<Vec<u8>> {
        match self {
            Body::None => Ok(Vec::new()),
            Body::Bytes(bytes) => Ok(bytes),
            Body::Stream(mut reader) => {
                let mut out = Vec::new();
                reader
                    .read_to_end(&mut out)
                    .await
                    .map_err(|e| ResponseError::new(format!("Could not read request body: {e}")))?;
                Ok(out)
            }
        }
    }

    pub fn into_reader(self) -> ResponseResult<Pin<Box<dyn AsyncRead + Unpin>>> {
        match self {
            Body::None => Ok(Box::pin(std::io::Cursor::new(Vec::new()))),
            Body::Bytes(bytes) => Ok(Box::pin(std::io::Cursor::new(bytes))),
            Body::Stream(reader) => Ok(reader),
        }
    }
}

impl From<Option<Vec<u8>>> for Body {
    fn from(value: Option<Vec<u8>>) -> Self {
        match value {
            Some(v) => Body::Bytes(v),
            None => Body::None,
        }
    }
}
