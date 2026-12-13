mod air_corps;
mod battle;
pub(crate) mod battle_info;
mod dispatch;
pub mod dto;
mod fleet;
pub(crate) mod formation;
pub(crate) mod minimap;
pub mod models;
mod parse;
mod port;
mod quest;
pub(crate) mod screen;
mod ship;

#[cfg(test)]
mod tests;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

use models::GameState;

// Re-export public functions used by other crates
pub use formation::hide_formation_hint;
pub use minimap::send_minimap_data;

#[cfg(test)]
use parse::extract_senka_from_clearitemget;
#[cfg(test)]
use port::get_material;

/// Send sync notification for changed files.
pub(super) fn notify_sync(state: &models::GameStateInner, paths: Vec<&str>) {
    if let Some(tx) = &state.sync_notifier {
        let _ = tx.try_send(crate::drive_sync::SyncCommand::UploadChanged(
            paths.into_iter().map(|s| s.to_string()).collect(),
        ));
    }
}

struct ApiWorkItem {
    endpoint: String,
    json: String,
    request_body: String,
}

/// FIFO entry point for intercepted API responses.
///
/// A single consumer performs parsing, raw-file writes, and state updates so a
/// slow disk write cannot let a later response overtake an earlier one.
pub(crate) struct ApiDispatcher {
    sender: mpsc::UnboundedSender<ApiWorkItem>,
}

impl ApiDispatcher {
    fn channel() -> (Self, mpsc::UnboundedReceiver<ApiWorkItem>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        (Self { sender }, receiver)
    }

    pub(crate) fn start(app: AppHandle, game_state: GameState) -> Self {
        let (dispatcher, mut receiver) = Self::channel();
        let inner = game_state.inner;

        tauri::async_runtime::spawn(async move {
            while let Some(work) = receiver.recv().await {
                // Navigation and game-state changes are processed in the same
                // order in which intercepted responses entered the queue.
                screen::update_from_api(&app, &work.endpoint);
                let parsed = parse::parse(&work.endpoint, &work.json, &work.request_body);

                // Briefly lock to allocate filename + sequence number (no I/O).
                let raw_info = {
                    let mut state = inner.write().await;
                    state
                        .sortie
                        .battle_logger
                        .allocate_raw_api_filename(&work.endpoint)
                };

                // Write the raw API dump outside the state lock. The single
                // consumer still prevents subsequent responses from passing it.
                let raw_filename = if let Some((dir, filename)) = raw_info {
                    if crate::battle_log::save_raw_api_to_disk(
                        &dir,
                        &filename,
                        &work.endpoint,
                        &work.request_body,
                        &work.json,
                    ) {
                        Some(filename)
                    } else {
                        None
                    }
                } else {
                    None
                };

                // Parsed outside the state lock; only the inventory observer reads it.
                let observed_json = serde_json::from_str::<serde_json::Value>(
                    work.json.strip_prefix("svdata=").unwrap_or(&work.json),
                )
                .ok();

                let mut state = inner.write().await;

                if let (Some(filename), Some(tx)) = (&raw_filename, &state.sync_notifier) {
                    let path = format!("raw_api/{}", filename);
                    let _ = tx.try_send(crate::drive_sync::SyncCommand::UploadChanged(vec![path]));
                }

                let equipped_before = crate::equipment_selector::assigned(&state);
                dispatch::apply(&mut state, parsed, &work.endpoint, &work.request_body, &app);
                match &observed_json {
                    Some(json) => crate::equipment_selector::observe_api(
                        &mut state,
                        &equipped_before,
                        &work.endpoint,
                        json,
                    ),
                    // The update could not be inspected: do not trust the list.
                    None => crate::equipment_selector::distrust(&mut state),
                }
            }

            log::error!("API dispatcher stopped because all senders were dropped");
        });

        dispatcher
    }

    fn enqueue(&self, work: ApiWorkItem) {
        if self.sender.send(work).is_err() {
            log::error!("Failed to enqueue intercepted API response");
        }
    }
}

/// Queue intercepted KanColle API data for ordered processing.
pub fn process_api(app_handle: &AppHandle, endpoint: &str, json_str: &str, request_body: &str) {
    // Raw endpoint traces are high-volume; semantic Command/Event/State action
    // logs remain available in release builds.
    #[cfg(debug_assertions)]
    crate::action_log::log("API", endpoint, &format!("body_len={}", json_str.len()));

    app_handle.state::<ApiDispatcher>().enqueue(ApiWorkItem {
        endpoint: endpoint.to_string(),
        json: json_str.to_string(),
        request_body: request_body.to_string(),
    });
}
