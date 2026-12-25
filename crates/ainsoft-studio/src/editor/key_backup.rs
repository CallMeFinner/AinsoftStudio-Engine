//! The "Signing key" page of the Export window.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::RichText;

use super::export_dialog::{export_button, export_field, export_notice, DIALOG_W};
use super::theme;
use crate::export_job::{self, backup};

#[derive(Default)]
pub(crate) struct KeyPage {
    restoring: bool,
    password: String,
    repeat: String,
    /// The last restore found a different key and waits for consent.
    confirm: bool,
    status: String,
    failed: bool,
}

impl KeyPage {
    fn report(&mut self, result: Result<String, String>) {
        self.failed = result.is_err();
        self.status = result.unwrap_or_else(|error| error);
    }

    fn back_up(&mut self, data_dir: &Path) {
        let result = if self.password != self.repeat {
            Err("The passwords do not match".to_string())
        } else {
            save_backup(data_dir, &self.password)
        };
        if result.is_ok() {
            self.password.clear();
            self.repeat.clear();
        }
        self.report(result);
    }

    fn restore(&mut self, data_dir: &Path, picked: &Path, replace: bool) {
        let result = std::fs::read(picked)
            .map_err(|e| format!("Cannot read the backup: {e}"))
            .and_then(|data| {
                backup::restore(&data_dir.join("export"), &data, &self.password, replace)
            });
        self.confirm = result == Ok(backup::Restored::WouldReplace);
        let result = result.map(|done| {
            if done == backup::Restored::WouldReplace {
                return "This phone has a different key. Games signed with it cannot be \
                        updated after replacing it."
                    .to_string();
            }
            self.password.clear();
            if let Err(error) = std::fs::remove_file(picked) {
                log::warn!("picked backup not removed: {error}");
            }
            "Signing key restored".to_string()
        });
        self.report(result);
        self.failed |= self.confirm;
    }
}

fn save_backup(data_dir: &Path, password: &str) -> Result<String, String> {
    let data = backup::create(&data_dir.join("export"), password)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let name = format!("ainsoft-signing-key-{time}.ainkey");
    let location = export_job::save(data_dir, &name, "application/octet-stream", &data)?;
    // Android 9 saves inside the app's own folder, which uninstalling removes.
    Ok(if location.contains("/Android/data/") {
        format!("Saved {location}. Copy it elsewhere: uninstalling deletes it.")
    } else {
        format!("Saved {location}. Keep a copy off this phone.")
    })
}

/// Returns true when the creator goes back to the export form.
pub(super) fn show(ui: &mut egui::Ui, page: &mut KeyPage, data_dir: Option<&Path>) -> bool {
    // A result replaces the explanation, so the page fits a phone.
    if page.status.is_empty() {
        ui.label(
            RichText::new(
                "Updates install only when signed with the same key. A forgotten password \
             cannot be recovered.",
            )
            .size(13.0)
            .color(theme::MUTED),
        );
    }
    let was_restoring = page.restoring;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut page.restoring, false, "Back up");
        ui.selectable_value(&mut page.restoring, true, "Restore");
    });
    if page.restoring != was_restoring {
        *page = KeyPage {
            restoring: page.restoring,
            ..KeyPage::default()
        };
    }

    let picked = data_dir.map(|d| d.join("export").join("picked_key.ainkey"));
    let chosen = picked.as_ref().is_some_and(|p| p.exists());
    if page.restoring {
        ui.horizontal(|ui| {
            if ui.button("Choose backup file").clicked() {
                if let Some(path) = picked.as_ref().filter(|p| p.exists()) {
                    if let Err(error) = std::fs::remove_file(path) {
                        log::warn!("old backup not removed: {error}");
                    }
                }
                page.confirm = false;
                page.status.clear();
                #[cfg(target_os = "android")]
                let opened = crate::android_save::pick_key();
                #[cfg(not(target_os = "android"))]
                let opened: Result<(), String> =
                    Err("Choosing a file works on Android only".into());
                if let Err(error) = opened {
                    page.report(Err(error));
                }
            }
            if chosen {
                ui.label(RichText::new("File chosen").color(theme::MUTED));
            }
        });
        // The picker is another screen; look for its file afterwards.
        ui.ctx().request_repaint_after(Duration::from_millis(300));
        export_field(ui, "Password", &mut page.password, "", DIALOG_W, true);
    } else {
        export_field(ui, "Password", &mut page.password, "", DIALOG_W, true);
        export_field(ui, "Repeat password", &mut page.repeat, "", DIALOG_W, true);
    }
    if !page.status.is_empty() {
        export_notice(ui, &page.status, page.failed);
    }

    ui.add_space(8.0);
    let mut back = false;
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let back_w = 110.0;
        if export_button(ui, "Back", back_w, false) {
            back = true;
        }
        let width = DIALOG_W - back_w - gap;
        let long_enough = page.password.chars().count() >= backup::MIN_PASSWORD;
        let ready = data_dir.is_some() && long_enough && (!page.restoring || chosen);
        let label = match (page.restoring, page.confirm) {
            (false, _) => "Save backup",
            (true, false) => "Restore key",
            (true, true) => "Replace my current key",
        };
        ui.add_enabled_ui(ready, |ui| {
            if !export_button(ui, label, width, true) {
                return;
            }
            let Some(dir) = data_dir else {
                return;
            };
            match &picked {
                Some(path) if page.restoring => page.restore(dir, path, page.confirm),
                _ => page.back_up(dir),
            }
        });
    });
    back
}
