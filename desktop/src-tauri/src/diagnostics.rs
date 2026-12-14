use gameroute_core::{route, Stop};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{self, Write},
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{ipc::Channel, Manager, State};

#[derive(Default)]
pub struct Tracer(Mutex<Option<Arc<Stop>>>);

#[derive(Clone, Serialize)]
pub struct Sample {
    address: Ipv4Addr,
    ms: f64,
    status: &'static str,
}

#[derive(Clone, Serialize)]
pub struct Hop {
    ttl: u8,
    status: &'static str,
    samples: [Option<Sample>; 2],
}

impl From<route::Hop> for Hop {
    fn from(h: route::Hop) -> Self {
        Self {
            ttl: h.ttl,
            status: h.outcome().label(),
            samples: h.probes.map(|probe| {
                probe.map(|r| Sample {
                    address: r.address,
                    ms: r.elapsed.as_secs_f64() * 1000.,
                    status: r.outcome.label(),
                })
            }),
        }
    }
}

#[tauri::command]
pub async fn trace_route(
    address: Ipv4Addr,
    progress: Channel<Hop>,
    tracer: State<'_, Tracer>,
) -> Result<Vec<Hop>, String> {
    let stop = Arc::new(Stop::default());
    {
        let mut slot = tracer.0.lock().map_err(|_| "Trace unavailable")?;
        if slot.is_some() {
            return Err("A trace is already running.".into());
        }
        *slot = Some(stop.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        // The final response is authoritative if the UI still has queued progress.
        let mut result = Vec::new();
        route::trace(address, &stop, |h| {
            let hop = Hop::from(h);
            progress.send(hop.clone()).map_err(io::Error::other)?;
            result.push(hop);
            Ok(())
        })
        .map(|_| result)
    })
    .await;
    tracer.0.lock().map_err(|_| "Trace unavailable")?.take();
    result
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stop_trace(tracer: State<'_, Tracer>) -> Result<(), String> {
    if let Some(stop) = tracer.0.lock().map_err(|_| "Trace unavailable")?.as_ref() {
        stop.cancel();
    }
    Ok(())
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Json,
    Txt,
}

fn write_report(dir: &Path, stamp: u128, format: Format, body: &str) -> io::Result<PathBuf> {
    let ext = match format {
        Format::Json => "json",
        Format::Txt => "txt",
    };
    if body.len() > 32 * 1024 * 1024 || body.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Report is empty or exceeds 32 MiB",
        ));
    }
    for n in 0..100 {
        let path = dir.join(format!("GameRoute-{stamp}-{n}.{ext}"));
        let mut file = match OpenOptions::new().create_new(true).write(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = file
            .write_all(body.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(io::Error::other("No unused report filename"))
}

#[tauri::command]
pub async fn save_report(
    app: tauri::AppHandle,
    format: Format,
    body: String,
) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&dir)?;
        write_report(&dir, stamp, format, &body)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|p| p.display().to_string())
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exports_are_exclusive_and_reject_empty_data() {
        let dir = std::env::temp_dir().join(format!(
            "gr-export-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let first = write_report(&dir, 12, Format::Txt, "one").unwrap();
        let second = write_report(&dir, 12, Format::Txt, "two").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(first).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(second).unwrap(), "two");
        assert!(write_report(&dir, 13, Format::Json, "").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unanswered_hop_keeps_null_samples() {
        let data = Hop::from(route::Hop {
            ttl: 2,
            probes: [None, None],
        });
        assert_eq!(
            serde_json::to_value(data).unwrap(),
            serde_json::json!({"ttl":2,"status":"timeout","samples":[null,null]})
        );
    }
}
