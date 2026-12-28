use nvml_wrapper::Nvml;

use crate::{
    cli::registry::NoQuery,
    common::response::{ResponseBody, ResponseError, ResponseResult, json_body},
};

use super::{
    Path as ModulePath,
    item::Path as ItemPath,
    models::{Gpu, GpuOptions, Info, MemoryUsage, Usage},
};

#[xnode_manager_macros::get("")]
pub async fn list(path: ModulePath, query: GpuOptions) -> ResponseResult<ResponseBody> {
    let _ = path;
    let nvml = init_nvml()?;
    let mut gpus = Vec::new();
    for id in list_gpu_ids(&nvml)? {
        let info_value = if query.info.unwrap_or(false) {
            read_info(&nvml, &id).await.ok()
        } else {
            None
        };
        let usage_value = if query.usage.unwrap_or(false) {
            read_usage(&nvml, &id).await.ok()
        } else {
            None
        };
        gpus.push(Gpu {
            id,
            info: info_value,
            usage: usage_value,
        });
    }
    json_body(&gpus)
}

#[xnode_manager_macros::get("info")]
pub async fn info(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    let nvml = init_nvml()?;
    json_body(&read_info(&nvml, &path.gpu).await?)
}

#[xnode_manager_macros::get("usage")]
pub async fn usage(path: ItemPath, query: NoQuery) -> ResponseResult<ResponseBody> {
    let _ = query;
    let nvml = init_nvml()?;
    json_body(&read_usage(&nvml, &path.gpu).await?)
}

pub async fn read_info(nvml: &Nvml, gpu: impl AsRef<str>) -> ResponseResult<Info> {
    let gpu = gpu.as_ref();

    let device = nvml
        .device_by_uuid(gpu)
        .map_err(|e| ResponseError::new(format!("Could not get device {gpu}: {e}")))?;

    let name = device
        .name()
        .map_err(|e| ResponseError::new(format!("Could not get name of device {gpu}: {e}")))?;

    Ok(Info { name })
}

pub async fn read_usage(nvml: &Nvml, gpu: impl AsRef<str>) -> ResponseResult<Usage> {
    let gpu = gpu.as_ref();

    let device = nvml
        .device_by_uuid(gpu)
        .map_err(|e| ResponseError::new(format!("Could not get device {gpu}: {e}")))?;

    let utilization_rates = device.utilization_rates().map_err(|e| {
        ResponseError::new(format!(
            "Could not get utilization_rates of device {gpu}: {e}"
        ))
    })?;

    let memory_info = device.memory_info().map_err(|e| {
        ResponseError::new(format!("Could not get memory_info of device {gpu}: {e}"))
    })?;

    Ok(Usage {
        compute: utilization_rates.gpu,
        memory: MemoryUsage {
            total: memory_info.total,
            available: memory_info.free,
        },
        power: device.power_usage().ok(),
    })
}

fn init_nvml() -> ResponseResult<Nvml> {
    Nvml::init().map_err(|e| ResponseError::new(format!("Could not initialize NVML: {e}")))
}

fn list_gpu_ids(nvml: &Nvml) -> ResponseResult<Vec<String>> {
    let count = nvml
        .device_count()
        .map_err(|e| ResponseError::new(format!("Could not get NVML count: {e}")))?;

    let mut ids = Vec::new();
    for index in 0..count {
        if let Ok(device) = nvml.device_by_index(index)
            && let Ok(id) = device.uuid()
        {
            ids.push(id);
        }
    }
    Ok(ids)
}
