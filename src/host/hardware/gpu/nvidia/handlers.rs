use actix_web::{Responder, get, web};
use nvml_wrapper::Nvml;

use crate::{
    cli::{EMPTY, Target, get, get_plan},
    host::hardware::cli::{IdAction, IdArgs},
    common::response::{ResponseError, ResponseResult, json_bytes, raw_response},
};

use super::models::{Gpu, GpuOptions, Info, MemoryUsage, Usage};

// ---------------------------------------------------------------------------
// CLI endpoints
// ---------------------------------------------------------------------------

pub async fn list_cli(options: &GpuOptions) -> ResponseResult<Vec<u8>> {
    let mut argv = vec!["host", "hardware", "gpu", "nvidia"];
    if options.info.unwrap_or(false) {
        argv.push("--info");
    }
    if options.usage.unwrap_or(false) {
        argv.push("--usage");
    }

    get(
        get_plan("host-hardware-gpu-nvidia", Target::Host, EMPTY),
        argv,
    )
    .await
}

pub async fn info_cli(gpu: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-gpu-nvidia", Target::Host, EMPTY),
        ["host", "hardware", "gpu", "nvidia", gpu, "info"],
    )
    .await
}

pub async fn usage_cli(gpu: &str) -> ResponseResult<Vec<u8>> {
    get(
        get_plan("host-hardware-gpu-nvidia", Target::Host, EMPTY),
        ["host", "hardware", "gpu", "nvidia", gpu, "usage"],
    )
    .await
}

// ---------------------------------------------------------------------------
// HTTP endpoints
// ---------------------------------------------------------------------------

#[get("")]
async fn nvidia_endpoint(options: web::Query<GpuOptions>) -> ResponseResult<impl Responder> {
    list_cli(&options).await.map(raw_response)
}

#[get("/info")]
async fn info_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    info_cli(&path.into_inner()).await.map(raw_response)
}

#[get("/usage")]
async fn usage_endpoint(path: web::Path<String>) -> ResponseResult<impl Responder> {
    usage_cli(&path.into_inner()).await.map(raw_response)
}

// ---------------------------------------------------------------------------
// Runner dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(args: &IdArgs) -> ResponseResult<Vec<u8>> {
    let nvml = Nvml::init()
        .map_err(|e| ResponseError::new(format!("Could not initialize NVML: {e}")))?;

    match &args.action {
        None if args.id.is_none() => {
            let count = nvml
                .device_count()
                .map_err(|e| ResponseError::new(format!("Could not get NVML count: {e}")))?;

            let mut gpus = Vec::new();
            for index in 0..count {
                if let Ok(device) = nvml.device_by_index(index)
                    && let Ok(id) = device.uuid()
                {
                    let gpu_info = if args.info {
                        info(&nvml, &id).await.ok()
                    } else {
                        None
                    };
                    let gpu_usage = if args.usage {
                        usage(&nvml, &id).await.ok()
                    } else {
                        None
                    };

                    gpus.push(Gpu {
                        id,
                        info: gpu_info,
                        usage: gpu_usage,
                    });
                }
            }

            json_bytes(&gpus)
        }
        None => {
            let id = args.id.as_deref().unwrap_or_default();
            json_bytes(&Some(info(&nvml, id).await?))
        }
        Some(IdAction::Info) => {
            let id = args
                .id
                .as_deref()
                .ok_or_else(|| ResponseError::new("A GPU id is required for info."))?;
            json_bytes(&info(&nvml, id).await?)
        }
        Some(IdAction::Usage) => {
            let id = args
                .id
                .as_deref()
                .ok_or_else(|| ResponseError::new("A GPU id is required for usage."))?;
            json_bytes(&usage(&nvml, id).await?)
        }
    }
}

pub async fn info(nvml: &Nvml, gpu: impl AsRef<str>) -> ResponseResult<Info> {
    let gpu = gpu.as_ref();

    let device = nvml
        .device_by_uuid(gpu)
        .map_err(|e| ResponseError::new(format!("Could not get device {gpu}: {e}")))?;

    let name = device
        .name()
        .map_err(|e| ResponseError::new(format!("Could not get name of device {gpu}: {e}")))?;

    Ok(Info { name })
}

pub async fn usage(nvml: &Nvml, gpu: impl AsRef<str>) -> ResponseResult<Usage> {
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
