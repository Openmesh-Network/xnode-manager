use clap::Args;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Metadata {
    File {},
    Folder {},
    Link {},
    Unknown {},
}

#[derive(Serialize, Deserialize)]
pub struct Size {
    pub exclusive: u64,
    pub shared: u64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct ReadFolderOptions {
    pub metadata: Option<bool>,
    pub size: Option<bool>,
    pub permissions: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct FolderItem {
    pub name: String,
    pub metadata: Option<Metadata>,
    pub size: Option<Size>,
}

#[derive(Args, Serialize, Deserialize)]
pub struct PathQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub path: String,
}

#[derive(Args, Serialize, Deserialize, Default)]
pub struct ReadFolderQuery {
    #[arg(long, allow_hyphen_values = true)]
    pub path: String,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<bool>,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<bool>,
}

impl ReadFolderQuery {
    pub fn options(&self) -> ReadFolderOptions {
        ReadFolderOptions {
            metadata: self.metadata,
            size: self.size,
            permissions: self.permissions,
        }
    }
}

#[derive(Args, Serialize, Deserialize)]
pub struct SourceDestinationQuery {
    #[arg(allow_hyphen_values = true)]
    pub source: String,
    #[arg(allow_hyphen_values = true)]
    pub destination: String,
}
