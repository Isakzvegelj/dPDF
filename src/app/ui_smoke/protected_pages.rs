//! Generated page-operation password lifecycle diagnostics on an isolated desktop.
use super::*;

impl SmokeCheck {
    pub(super) fn protected_pages_advance(
        &mut self,
        app: &mut Application,
        ui: &Workspace,
        mode: &str,
    ) {
        let result = (|| -> anyhow::Result<()> {
            anyhow::ensure!(
                matches!(
                    mode,
                    "unlock"
                        | "cancel-first"
                        | "cancel-later"
                        | "close"
                        | "shutdown"
                        | "alias"
                        | "queue"
                        | "stale"
                        | "budget"
                        | "destination-alias"
                        | "compatibility"
                ),
                "Unknown protected page diagnostic"
            );
            let destination = PathBuf::from(
                std::env::var_os("DPDF_SMOKE_PAGE_DESTINATION")
                    .ok_or_else(|| anyhow::anyhow!("Missing page destination"))?,
            );
            if self.stage == 0 {
                if !ui.get_review_ready() || !app.pages.iter().any(|page| page.ready) {
                    return Ok(());
                }
                let additional: Vec<PathBuf> =
                    serde_json::from_str(&std::env::var("DPDF_SMOKE_PAGE_INPUTS")?)?;
                let kind = match std::env::var("DPDF_SMOKE_PAGE_OPERATION")?.as_str() {
                    "replace" => OperationKind::Replace,
                    "insert" => OperationKind::Insert,
                    "merge" => OperationKind::Merge,
                    _ => anyhow::bail!("Unknown generated page operation"),
                };
                self.tab_identity = Some(app.tabs[app.active].info.id);
                let request = Command::ExportPages {
                    id: self.tab_identity.unwrap(),
                    operation: PageOperation {
                        kind,
                        pages: if kind == OperationKind::Insert {
                            "11"
                        } else {
                            "10"
                        }
                        .into(),
                        source_pages: "1".into(),
                    },
                    additional,
                    destination: destination.clone(),
                };
                anyhow::ensure!(app.command(ui, request), "Page request was not admitted");
                app.export_pending = true;
                ui.set_export_busy(true);
                self.stage = 1;
                return Ok(());
            }
            if self.stage == 2 {
                if app.export_pending {
                    return Ok(());
                }
                anyhow::ensure!(
                    !ui.get_export_busy() && !ui.get_password_required(),
                    "Cancelled page operation retained its prompt or busy state"
                );
                if mode == "close" {
                    anyhow::ensure!(app.tabs.is_empty(), "Close retained the owner tab");
                } else {
                    anyhow::ensure!(
                        app.tabs.len() == 1 && app.tabs[0].info.id == self.tab_identity.unwrap(),
                        "Password cancellation closed or replaced the primary tab"
                    );
                }
                println!(
                    "protected-pages: whole operation cancelled; owner and prompt lifecycle verified"
                );
                self.stage = 99;
                let _ = slint::quit_event_loop();
                return Ok(());
            }
            if !app.export_pending {
                if mode == "budget" {
                    anyhow::ensure!(
                        ui.get_status().contains("budget"),
                        "Expected bounded snapshot refusal: {}",
                        ui.get_status()
                    );
                    anyhow::ensure!(
                        !ui.get_password_required(),
                        "Budget refusal retained prompt"
                    );
                    println!(
                        "protected-pages: snapshot budget refused before authentication/publication"
                    );
                } else if mode == "compatibility" {
                    anyhow::ensure!(
                        ui.get_status().contains("cannot preserve"),
                        "Metadata loss after unlocking was not refused: {}",
                        ui.get_status()
                    );
                    anyhow::ensure!(
                        !ui.get_password_required()
                            && app.tabs.len() == 1
                            && self.protected_retries == 1,
                        "Metadata refusal did not retire its authenticated operation"
                    );
                    println!(
                        "protected-pages: metadata refused after authentication before publication"
                    );
                } else if mode == "destination-alias" {
                    anyhow::ensure!(
                        ui.get_status().contains("protected input"),
                        "Destination alias was not refused: {}",
                        ui.get_status()
                    );
                    anyhow::ensure!(
                        !ui.get_password_required() && app.tabs.len() == 1,
                        "Alias refusal retained a prompt or changed the owner"
                    );
                    println!("protected-pages: destination alias refused before publication");
                } else {
                    if !app.tabs.iter().any(|tab| tab.info.path == destination) {
                        // Export completion precedes asynchronous reopening.
                        anyhow::ensure!(
                            !app.opening.is_empty(),
                            "Page operation failed: {}",
                            ui.get_status()
                        );
                        return Ok(());
                    }
                    let expected: usize = std::env::var("DPDF_SMOKE_PAGE_PROMPTS")?.parse()?;
                    anyhow::ensure!(
                        self.protected_prompts == expected && self.protected_retries == expected,
                        "Protected input/retry count differed from fixture"
                    );
                    anyhow::ensure!(
                        !ui.get_password_required() && !ui.get_export_busy(),
                        "Success retained a prompt or busy state"
                    );
                    if mode == "queue" {
                        anyhow::ensure!(
                            self.protected_saved_text && app.tabs.len() == 3,
                            "Concurrent document-open password did not complete independently"
                        );
                    }
                    println!(
                        "protected-pages: authenticated snapshots, wrong retry and publication verified"
                    );
                }
                self.stage = 99;
                let _ = slint::quit_event_loop();
                return Ok(());
            }
            let Some((target, _, wrong)) = app.passwords.front().cloned() else {
                return Ok(());
            };
            let password = std::env::var("DPDF_SMOKE_PAGE_PASSWORD")?;
            let PasswordTarget::PageInput(request) = target else {
                anyhow::ensure!(mode == "queue", "Unexpected document-open password target");
                ui.set_password_text(password.into());
                self.pending_key = Some((false, slint::platform::Key::Return.into()));
                return Ok(());
            };
            let passwords: Vec<String> =
                serde_json::from_str(&std::env::var("DPDF_SMOKE_PAGE_PASSWORDS")?)?;
            let password = passwords
                .get(request.input as usize - 1)
                .ok_or_else(|| anyhow::anyhow!("Missing generated input password"))?;
            if self.protected_request != Some(request) {
                self.protected_request = Some(request);
                self.protected_prompts += 1;
                self.password_attempts = 0;
                self.protected_wait = 0;
            }
            if mode == "shutdown" {
                println!("protected-pages: shutdown while awaiting immutable protected input");
                self.stage = 99;
                let _ = slint::quit_event_loop();
                return Ok(());
            }
            if mode == "close" {
                app.close(ui, app.active);
                self.stage = 2;
                return Ok(());
            }
            if mode == "cancel-first" || (mode == "cancel-later" && self.protected_prompts == 2) {
                self.pending_key = Some((false, slint::platform::Key::Escape.into()));
                self.stage = 2;
                return Ok(());
            }
            if self.password_attempts == 0 {
                if mode == "destination-alias" {
                    let paths: Vec<PathBuf> =
                        serde_json::from_str(&std::env::var("DPDF_SMOKE_PAGE_INPUTS")?)?;
                    std::fs::remove_file(&destination)?;
                    std::fs::hard_link(&paths[0], &destination)?;
                }
                if mode == "alias" {
                    let path: Vec<PathBuf> =
                        serde_json::from_str(&std::env::var("DPDF_SMOKE_PAGE_INPUTS")?)?;
                    let replacement = std::fs::read(
                        std::env::var_os("DPDF_SMOKE_PAGE_MUTATION")
                            .ok_or_else(|| anyhow::anyhow!("Missing generated mutation"))?,
                    )?;
                    std::fs::write(&path[0], replacement)?;
                }
                if mode == "queue" && !self.password_queue_started {
                    self.password_queue_started = true;
                    ui.set_password_text("generated in-progress input".into());
                    app.open(
                        ui,
                        PathBuf::from(
                            std::env::var_os("DPDF_SMOKE_PAGE_QUEUED")
                                .ok_or_else(|| anyhow::anyhow!("Missing queued fixture"))?,
                        ),
                    );
                    return Ok(());
                }
                if mode == "queue" && !self.protected_saved_text {
                    if app.passwords.len() < 2 {
                        return Ok(());
                    }
                    anyhow::ensure!(
                        ui.get_password_text() == "generated in-progress input",
                        "Queued document reset the active page-input entry"
                    );
                    self.protected_saved_text = true;
                }
                if mode == "stale" {
                    if self.protected_wait == 0 {
                        let stale_input = pdf::PagePasswordRequest {
                            input: request.input + 1,
                            ..request
                        };
                        let stale_generation = pdf::PagePasswordRequest {
                            generation: request.generation + 1,
                            ..request
                        };
                        anyhow::ensure!(
                            app.command(ui, Command::PagePassword(stale_input, None)),
                            "Stale-input request not admitted"
                        );
                        anyhow::ensure!(
                            app.command(ui, Command::PagePassword(stale_generation, None)),
                            "Stale-generation request not admitted"
                        );
                        self.protected_wait = self.ticks + 5;
                        return Ok(());
                    }
                    if self.ticks < self.protected_wait {
                        return Ok(());
                    }
                }
                ui.set_password_text("generated incorrect input".into());
                self.password_attempts = 1;
            } else {
                anyhow::ensure!(
                    wrong && ui.get_password_error().contains("Incorrect"),
                    "Wrong secondary password was not a retry"
                );
                self.protected_retries += 1;
                ui.set_password_text(password.as_str().into());
                self.password_attempts = 2;
            }
            self.pending_key = Some((false, slint::platform::Key::Return.into()));
            Ok(())
        })();
        if let Err(error) = result {
            self.failure = Some(format!("{error:#}"));
            let _ = slint::quit_event_loop();
        }
    }
}
