#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod sessions;
use gameroute_core::Stop;
use sessions::{Recent, Request, Tick};
use std::sync::{Arc, Mutex};
use tauri::{ipc::Channel, State};

#[derive(Default)]
struct Active(Mutex<Option<Arc<Stop>>>);

#[tauri::command]
async fn start_test(
    request: Request,
    progress: Channel<Tick>,
    active: State<'_, Active>,
) -> Result<Recent, String> {
    let stop = Arc::new(Stop::default());
    {
        let mut slot = active.0.lock().map_err(|_| "Session state unavailable")?;
        if slot.is_some() {
            return Err("A test is already running.".into());
        }
        *slot = Some(stop.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        sessions::execute(request, &stop, |tick| {
            progress.send(tick).map_err(std::io::Error::other)
        })
    })
    .await;
    active
        .0
        .lock()
        .map_err(|_| "Session state unavailable")?
        .take();
    result.map_err(|e| e.to_string())?
}

#[tauri::command]
fn stop_test(active: State<'_, Active>) -> Result<(), String> {
    if let Some(stop) = active
        .0
        .lock()
        .map_err(|_| "Session state unavailable")?
        .as_ref()
    {
        stop.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn history(id: Option<i64>) -> Result<Vec<Recent>, String> {
    tauri::async_runtime::spawn_blocking(move || sessions::read(id))
        .await
        .map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .manage(Active::default())
        .manage(diagnostics::Tracer::default())
        .invoke_handler(tauri::generate_handler![
            start_test,
            stop_test,
            history,
            diagnostics::trace_route,
            diagnostics::stop_trace,
            diagnostics::save_report
        ])
        .run(tauri::generate_context!())
        .expect("could not start GameRoute");
}
