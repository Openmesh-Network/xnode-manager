use std::path::Path;

use actix_web::{Responder, get, web};

use crate::{
    cli::{BTRFS_ENV, Target, get, get_plan},
    host::hardware::cli::IdArgs,
    common::{
        btrfs::filesystem::show,
        file::{ReadFolderOptions, read_file, read_link, read_folder},
        response::{ResponseError, ResponseResult, json_bytes, raw_response},
        string::escaped_utf8_from_bytes,
    },
};

use super::models::{Disk, DiskOptions, Usage};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli(options: &DiskOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "hardware", "disk"];
    if options.usage.unwrap_or(false) {
        argv.push("--usage");
    }

    get(
        get_plan("host-hardware-disk", Target::Host, BTRFS_ENV),
        argv,
    )
    .await
}

pub async fn usage_cli(disk: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-disk", Target::Host, BTRFS_ENV),
        ["host", "hardware", "disk", disk, "usage"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn disk_endpoint(options: web::Query<DiskOptions>) -> ResponseResult<impl Responder> {
    list_cli(&options).await.map(raw_response)
}

#[get("/usage")]
pub async fn usage_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    usage_cli(&path.into_inner()).await.map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &IdArgs) -> ResponseResult<Vec<u8>> {
    match &args.action {
        None if args.id.is_none() => {
            let items = read_folder("/dev/mapper", &ReadFolderOptions::default())
                .await?
                .into_iter()
                .map(|item| item.name)
                .filter(|name| {
                    name.strip_prefix("disk")
                        .map(|rest| rest.chars().all(|c| c.is_ascii_digit()))
                        .unwrap_or(false)
                })
                .collect::<Vec<_>>();

            let mut disks = Vec::new();
            for id in items {
                let usage = if args.usage {
                    usage(&id).await.ok()
                } else {
                    None
                };
                disks.push(Disk { id, usage });
            }

            json_bytes(&disks)
        }
        _ => {
            let id = args
                .id
                .as_deref()
                .ok_or_else(|| ResponseError::new("A disk id is required for usage."))?;
            json_bytes(&usage(id).await?)
        }
    }
}

pub async fn usage(disk: impl AsRef<str>) -> ResponseResult<Usage> {
    let disk = disk.as_ref();
    let path = Path::new("/dev/mapper").join(disk);

    let storage = show(&path).await?;

    let link = read_link(&path).await?;
    let block_name = link.file_name().ok_or_else(|| {
        ResponseError::new(format!(
            "{path} doesn't link to a file.",
            path = path.display()
        ))
    })?;

    let (sectors_read, sectors_written) =
        read_file(Path::new("/sys/block").join(block_name).join("stat"))
            .await
            .map(escaped_utf8_from_bytes)
            .and_then(|content| {
                let mut fields = content.split_whitespace().skip(2);
                let sectors_read: u64 = fields
                    .next()
                    .ok_or_else(|| {
                        ResponseError::new(format!("Missing sectors_read from {content}"))
                    })?
                    .parse()
                    .map_err(|e| {
                        ResponseError::new(format!("Could not convert sectors_read to u64: {e}"))
                    })?;

                let mut fields = fields.skip(3);
                let sectors_written: u64 = fields
                    .next()
                    .ok_or_else(|| {
                        ResponseError::new(format!("Missing sectors_written from {content}"))
                    })?
                    .parse()
                    .map_err(|e| {
                        ResponseError::new(format!("Could not convert sectors_written to u64: {e}"))
                    })?;

                Ok((sectors_read, sectors_written))
            })?;

    Ok(Usage {
        total: storage.total,
        used: storage.used,
        read: sectors_read * 512,
        written: sectors_written * 512,
    })
}
