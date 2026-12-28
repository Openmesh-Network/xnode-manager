use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Args, Serialize, Deserialize, Default)]
pub struct SecretOptions {
    /// Include the decrypted secret values when listing.
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub get: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct Secret {
    pub id: String,
    pub get: Option<Vec<u8>>,
}
