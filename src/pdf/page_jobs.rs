//! Sequential input snapshots and image decoding; native image pages stay on the PDF owner.
use super::*;
use crate::assembly::{PageOperation, SourceSnapshot, StagedExport};
use crate::background_jobs::Ticket;

// The primary is an existing shared snapshot. This budget covers additional
// retained bytes, including ciphertext plus bounded plaintext during unlock.
const SNAPSHOT_BUDGET: usize = 256 * 1024 * 1024;

struct Unlock {
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    input: u64,
    password: String,
}

pub(super) struct Password {
    work: Work,
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    input: u64,
    wrong: bool,
}

struct Generated {
    path: PathBuf,
    bytes: Vec<u8>,
    unit: f64,
}

pub(super) struct Work {
    target: crate::image_pages::Target,
    inputs: std::vec::IntoIter<PathBuf>,
    sources: Vec<SourceSnapshot>,
    operation: PageOperation,
    destination: PathBuf,
    unit: Option<f64>,
    generated: Option<Generated>,
    retained: usize,
    input: u64,
    unlock: Option<Unlock>,
}

pub(super) struct Image {
    work: Work,
    path: PathBuf,
    prepared: crate::image_pages::PreparedImage,
}

impl Work {
    fn retain(&mut self, path: PathBuf, bytes: Arc<Vec<u8>>) -> Result<()> {
        ensure!(
            bytes.len() <= SNAPSHOT_BUDGET - self.retained,
            "Additional page snapshots exceed their 256-MiB operation budget"
        );
        self.retained += bytes.len();
        self.sources.push(SourceSnapshot { path, bytes });
        Ok(())
    }

    pub(super) fn run(mut self, cancel: &std::sync::atomic::AtomicBool) -> Result<ReviewData> {
        crate::background_jobs::check_cancelled(Some(cancel))?;
        if let Some(unlock) = self.unlock.take() {
            use crate::encrypted::PasswordState;
            match crate::encrypted::password_state(&unlock.bytes, &unlock.password, Some(cancel))? {
                PasswordState::Required => {
                    return Ok(ReviewData::PagePassword(Box::new(Password {
                        work: self,
                        path: unlock.path,
                        bytes: unlock.bytes,
                        input: unlock.input,
                        wrong: true,
                    })));
                }
                PasswordState::Unencrypted => {
                    bail!("Protected input snapshot unexpectedly changed")
                }
                PasswordState::Accepted => {
                    let available = SNAPSHOT_BUDGET - self.retained - unlock.bytes.len();
                    let bytes = crate::encrypted::decrypt_bounded(
                        &unlock.bytes,
                        &unlock.password,
                        Some(cancel),
                        available,
                    )?;
                    self.retain(unlock.path, bytes)?;
                }
            }
        }
        if let Some(generated) = self.generated.take() {
            let bytes = crate::pdf_units::set_image_page_unit_cancellable(
                generated.bytes,
                generated.unit,
                Some(cancel),
            )?;
            self.retain(generated.path, Arc::new(bytes))?;
        }
        while let Some(path) = self.inputs.next() {
            self.input += 1;
            let (bytes, image) = crate::image_pages::read_source_bounded(
                &path,
                Some(cancel),
                SNAPSHOT_BUDGET - self.retained,
            )?;
            if image {
                let unit = match self.unit {
                    Some(unit) => unit,
                    None => {
                        let unit = self.target.unit(&self.sources[0], Some(cancel))?;
                        self.unit = Some(unit);
                        unit
                    }
                };
                let prepared = self
                    .target
                    .prepare(bytes, unit, Some(cancel))
                    .with_context(|| format!("Import page image {}", path.display()))?;
                // At most one decoded image is handed off at a time. Do not
                // accumulate RGBA for every selected image before native creation.
                return Ok(ReviewData::PageImage(Box::new(Image {
                    work: self,
                    path,
                    prepared,
                })));
            }
            use crate::encrypted::PasswordState;
            let state = crate::encrypted::password_state(&bytes, "", Some(cancel))?;
            let bytes = Arc::new(bytes);
            match state {
                PasswordState::Required => {
                    let input = self.input;
                    return Ok(ReviewData::PagePassword(Box::new(Password {
                        work: self,
                        path,
                        bytes,
                        input,
                        wrong: false,
                    })));
                }
                PasswordState::Accepted => {
                    let available = SNAPSHOT_BUDGET - self.retained - bytes.len();
                    let plain =
                        crate::encrypted::decrypt_bounded(&bytes, "", Some(cancel), available)?;
                    self.retain(path, plain)?;
                }
                PasswordState::Unencrypted => self.retain(path, bytes)?,
            }
        }
        let protected = self
            .sources
            .iter()
            .map(|source| source.path.clone())
            .collect();
        let staged = StagedExport::new(&self.destination, protected)?;
        let result = crate::assembly::export_cancellable(
            &self.sources,
            &self.operation,
            staged.path(),
            Some(cancel),
        )?;
        crate::background_jobs::check_cancelled(Some(cancel))?;
        Ok(ReviewData::Exported(staged.with_pages(result.pages)))
    }
}

pub(super) struct Pending {
    pub(super) request: Request,
    waiting: Option<(Ticket, Password)>,
}

pub(super) fn start(
    documents: &HashMap<DocumentId, OpenDocument<'_>>,
    jobs: &mut Jobs<ReviewWork, ReviewData>,
    id: DocumentId,
    operation: PageOperation,
    inputs: Vec<PathBuf>,
    destination: PathBuf,
) -> Result<Pending> {
    let document = documents.get(&id).context("Document was closed")?;
    let target = crate::image_pages::Target::new(&document.pdf, &operation, !inputs.is_empty())?;
    let source = SourceSnapshot {
        path: document.path.clone(),
        bytes: document.working_bytes()?,
    };
    let work = Work {
        target,
        inputs: inputs.into_iter(),
        sources: vec![source],
        operation,
        destination,
        unit: None,
        generated: None,
        retained: 0,
        input: 0,
        unlock: None,
    };
    let request = jobs.submit(id, ReviewWork::Pages(Box::new(work)))?;
    Ok(Pending {
        request,
        waiting: None,
    })
}

pub(super) fn password_reply(
    pending: &mut HashMap<u64, Pending>,
    jobs: &Jobs<ReviewWork, ReviewData>,
    responses: &SyncSender<Event>,
    target: PagePasswordRequest,
    password: Option<String>,
) {
    let Some(state) = pending.get(&target.generation) else {
        return;
    };
    let Some((ticket, prompt)) = &state.waiting else {
        return;
    };
    // A delayed UI reply cannot unlock another input, operation or tab.
    if state.request.id != target.id || prompt.input != target.input {
        return;
    }
    let matches = state.request.matches(ticket);
    let mut state = pending.remove(&target.generation).unwrap();
    let result = (|| -> Result<()> {
        ensure!(matches, "Page export cancelled before password reply");
        let password = password.context("Page export cancelled at protected input")?;
        crate::encrypted::validate_password(&password)?;
        let (ticket, prompt) = state.waiting.take().unwrap();
        let mut work = prompt.work;
        work.unlock = Some(Unlock {
            path: prompt.path,
            bytes: prompt.bytes,
            input: prompt.input,
            password,
        });
        jobs.continue_task(ticket, ReviewWork::Pages(Box::new(work)))?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            pending.insert(target.generation, state);
        }
        Err(error) => {
            state.request.cancel();
            let _ = responses.send(Event::ExportFinished(Err(format!("{error:#}"))));
        }
    }
}

pub(super) fn completed(
    pdfium: &Pdfium,
    documents: &HashMap<DocumentId, OpenDocument<'_>>,
    pending: &mut HashMap<u64, Pending>,
    jobs: &Jobs<ReviewWork, ReviewData>,
    responses: &SyncSender<Event>,
    completion: Reply<ReviewData>,
) {
    let generation = completion.ticket.request.generation;
    let Some(mut state) = pending.remove(&generation) else {
        return;
    };
    if !state.request.matches(&completion.ticket) {
        let _ = responses.send(Event::ExportFinished(Err(
            "Page export cancelled before publication".into(),
        )));
        return;
    }
    let result = (|| -> Result<Option<crate::assembly::ExportResult>> {
        ensure!(
            documents.contains_key(&state.request.id),
            "Document was closed"
        );
        match completion.result {
            Ok(ReviewData::PagePassword(prompt)) => {
                let target = PagePasswordRequest {
                    id: state.request.id,
                    generation,
                    input: prompt.input,
                };
                let path = prompt.path.clone();
                let wrong = prompt.wrong;
                state.waiting = Some((completion.ticket, *prompt));
                responses
                    .send(Event::PagePasswordRequired(target, path, wrong))
                    .map_err(|_| anyhow::anyhow!("Password prompt receiver closed"))?;
                pending.insert(generation, state);
                Ok(None)
            }
            Ok(ReviewData::PageImage(image)) => {
                let Image {
                    mut work,
                    path,
                    prepared,
                } = *image;
                let (bytes, unit) = prepared.create(pdfium)?;
                work.generated = Some(Generated { path, bytes, unit });
                jobs.continue_task(completion.ticket, ReviewWork::Pages(Box::new(work)))?;
                pending.insert(generation, state);
                Ok(None)
            }
            Ok(ReviewData::Exported(staged)) => {
                ensure!(
                    state.request.claim_publication(&completion.ticket),
                    "Export cancelled before publication"
                );
                Ok(Some(staged.publish()?))
            }
            Err(message) => bail!(message),
            _ => bail!("Unexpected page preparation result"),
        }
    })();
    match result {
        Ok(None) => {}
        result => {
            let _ = responses.send(Event::ExportFinished(
                result
                    .and_then(|value| value.context("Missing page export result"))
                    .map_err(|error| format!("{error:#}")),
            ));
        }
    }
}
