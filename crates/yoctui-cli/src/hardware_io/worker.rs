use super::*;

enum HardwareWork {
    OpenDesktop {
        document: yoctui_model::HardwareDocument,
        root: Option<PathBuf>,
    },
    Project(yoctui_model::HardwareProjectRequest),
    Browse {
        generation: u64,
        directory: PathBuf,
    },
    Load {
        root: Option<PathBuf>,
        request: HardwareLoadRequest,
    },
}

#[derive(Default)]
pub(crate) struct HardwareIo {
    worker: Option<JoinHandle<Action>>,
    queued: std::collections::VecDeque<HardwareWork>,
    recognition: Option<ocr::Recognition>,
}

impl HardwareIo {
    pub(crate) fn submit(&mut self, effect: Effect) {
        let work = match effect {
            Effect::Hardware(HardwareEffect::OpenDesktop { document, root }) => {
                HardwareWork::OpenDesktop { document, root }
            }
            Effect::Hardware(HardwareEffect::LoadProject { root, request }) => HardwareWork::Load {
                root: Some(root),
                request,
            },
            Effect::Hardware(HardwareEffect::Project(request)) => HardwareWork::Project(request),
            Effect::Hardware(HardwareEffect::Browse {
                generation,
                directory,
            }) => HardwareWork::Browse {
                generation,
                directory,
            },
            Effect::Hardware(HardwareEffect::Load(request)) => HardwareWork::Load {
                root: None,
                request,
            },
            _ => return,
        };
        // Rapid paging supersedes earlier page loads, never an unrelated
        // operation. The model serializes project writes until completion.
        if !matches!(work, HardwareWork::Project(_)) {
            self.queued
                .retain(|item| std::mem::discriminant(item) != std::mem::discriminant(&work));
        }
        self.queued.push_back(work);
        self.start();
    }

    fn start(&mut self) {
        if self.worker.is_some() {
            return;
        }
        self.worker = self.queued.pop_front().map(|work| {
            tokio::spawn(async move {
                match work {
                    HardwareWork::OpenDesktop { document, root } => {
                        let result = super::desktop::open(document, root).await;
                        Action::Hardware(HardwareAction::DesktopOpened {
                            result: result.map_err(|error| format!("{error:#}")),
                        })
                    }
                    HardwareWork::Project(request) => {
                        let generation = request.generation;
                        tokio::task::spawn_blocking(move || projects::run(request))
                            .await
                            .unwrap_or_else(|error| {
                                Action::Hardware(HardwareAction::Project(
                                    yoctui_model::HardwareProjectAction::Finished {
                                        generation,
                                        result: Err(format!("Project worker failed: {error}")),
                                    },
                                ))
                            })
                    }
                    HardwareWork::Browse {
                        generation,
                        directory,
                    } => match tokio::task::spawn_blocking(move || browse_directory(&directory))
                        .await
                    {
                        Ok(Ok((directory, entries))) => {
                            Action::Hardware(HardwareAction::BrowserLoaded {
                                generation,
                                directory,
                                entries,
                            })
                        }
                        Ok(Err(error)) => Action::Hardware(HardwareAction::BrowserFailed {
                            generation,
                            message: error.to_string(),
                        }),
                        Err(error) => Action::Hardware(HardwareAction::BrowserFailed {
                            generation,
                            message: format!("Hardware browser worker failed: {error}"),
                        }),
                    },
                    HardwareWork::Load { root, request } => load_preview(root, request).await,
                }
            })
        });
    }

    pub(crate) async fn poll(&mut self, app: &mut App) -> bool {
        let ocr_changed = ocr::Recognition::poll(&mut self.recognition, app).await;
        if !self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            return ocr_changed;
        }
        let action = self
            .worker
            .take()
            .expect("finished Hardware worker")
            .await
            .unwrap_or_else(|error| {
                let generation = app
                    .hardware
                    .viewer
                    .as_ref()
                    .map_or(0, |viewer| viewer.generation);
                Action::Hardware(HardwareAction::PreviewFailed {
                    generation,
                    message: format!("Hardware worker failed: {error}"),
                })
            });
        if let Some(Effect::Hardware(HardwareEffect::RecognizePdf { root, request })) =
            yoctui_model::update(app, action)
        {
            self.recognition = Some(ocr::Recognition::start(root, request));
        }
        self.start();
        true
    }
}

async fn load_preview(root: Option<PathBuf>, request: HardwareLoadRequest) -> Action {
    let generation = request.generation;
    // Revalidate project paths on disk before opening them.
    let validated = if let Some(root) = root {
        let path = request.document.path.clone();
        tokio::task::spawn_blocking(move || projects::validate_preview(&root, &path))
            .await
            .map_err(anyhow::Error::from)
            .flatten()
    } else {
        Ok(())
    };
    let preview = match validated {
        Err(error) => Err(error),
        Ok(()) => load_document(request).await,
    };
    Action::Hardware(match preview {
        Ok((page_count, preview, searchable_text)) => HardwareAction::PreviewLoaded {
            generation,
            page_count,
            preview,
            searchable_text,
        },
        Err(error) => HardwareAction::PreviewFailed {
            generation,
            message: format!("{error:#}"),
        },
    })
}
