use clap::{Args, Subcommand};

use crate::{
    cli::{EMPTY, Kind, Plan, Target, get_plan, post_plan},
    common::response::ResponseResult,
};

#[derive(Subcommand)]
pub enum FileCommand {
    Metadata(PathArgs),
    Size(PathArgs),
    ReadFile(PathArgs),
    ReadFolder(ReadFolderArgs),
    ReadLink(PathArgs),
    Move(SourceDestinationArgs),
    Copy(SourceDestinationArgs),
    WriteLink(SourceDestinationArgs),
    Remove(PathArgs),
    CreateFolder(PathArgs),
    WriteFile(PathArgs),
}

#[derive(Args)]
pub struct PathArgs {
    #[arg(long, allow_hyphen_values = true)]
    pub path: String,
}

#[derive(Args)]
pub struct ReadFolderArgs {
    #[arg(long, allow_hyphen_values = true)]
    pub path: String,
    #[arg(long)]
    pub metadata: bool,
    #[arg(long)]
    pub size: bool,
    #[arg(long)]
    pub permissions: bool,
}

#[derive(Args)]
pub struct SourceDestinationArgs {
    #[arg(allow_hyphen_values = true)]
    pub source: String,
    #[arg(allow_hyphen_values = true)]
    pub destination: String,
}

impl FileCommand {
    pub fn plan(&self, prefix: &str, target: Target) -> ResponseResult<Plan> {
        let (kind, label, body) = match self {
            FileCommand::Metadata(_) => (Kind::Get, "metadata", false),
            FileCommand::Size(_) => (Kind::Get, "size", false),
            FileCommand::ReadFile(_) => (Kind::Get, "read-file", false),
            FileCommand::ReadFolder(_) => (Kind::Get, "read-folder", false),
            FileCommand::ReadLink(_) => (Kind::Get, "read-link", false),
            FileCommand::Move(_) => (Kind::Post, "move", false),
            FileCommand::Copy(_) => (Kind::Post, "copy", false),
            FileCommand::WriteLink(_) => (Kind::Post, "write-link", false),
            FileCommand::Remove(_) => (Kind::Post, "remove", false),
            FileCommand::CreateFolder(_) => (Kind::Post, "create-folder", false),
            FileCommand::WriteFile(_) => (Kind::Post, "write-file", true),
        };

        Ok(match kind {
            Kind::Get => get_plan(format!("{prefix}-file-{label}"), target, EMPTY),
            Kind::Post => post_plan(format!("{prefix}-file-{label}"), target, EMPTY, body),
        })
    }
}
