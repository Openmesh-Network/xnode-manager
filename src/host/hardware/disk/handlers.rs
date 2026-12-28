use std::path::Path as FsPath;

use crate::{
    cli::registry::NoQuery,
    common::{
        btrfs::filesystem::show,
        file::{ReadFolderOptions, read_file, read_folder, read_link},
        response::{ResponseBody, ResponseError, ResponseResult, json_body},
        string::escaped_utf8_from_bytes,
    },
};

use super::{
    Path as ModulePath,
    item::Path as ItemPath,
    models::{Disk, DiskOptions, Usage},
};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: DiskOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    let mut disks = Vec::new();
    for id in list_disk_ids().await? {
        let usage_value = if query.usage.unwrap_or(false) {
            read_usage(&id).await.ok()
        } else {
            None
        };
        disks.push(Disk {
            id,
            usage: usage_value,
        });
    }
    json_body(&disks)
}

#[xnode_manager_macros::get("usage")]
pub async fn usage(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    json_body(&read_usage(&path.disk).await?)
}

pub async fn read_usage(disk: impl AsRef<str>) -> ResponseResult<Usage> {
    let disk = disk.as_ref();
    let path = FsPath::new("/dev/mapper").join(disk);

    let storage = show(&path).await?;

    let link = read_link(&path).await?;
    let block_name = link.file_name().ok_or_else(|| {
        ResponseError::new(format!(
            "{path} doesn't link to a file.",
            path = path.display()
        ))
    })?;

    let (sectors_read, sectors_written) =
        read_file(FsPath::new("/sys/block").join(block_name).join("stat"))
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

async fn list_disk_ids() -> ResponseResult<Vec<String>> {
    Ok(read_folder("/dev/mapper", &ReadFolderOptions::default())
        .await?
        .into_iter()
        .map(|item| item.name)
        .filter(|name| {
            name.strip_prefix("disk")
                .map(|rest| rest.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or(false)
        })
        .collect())
}
