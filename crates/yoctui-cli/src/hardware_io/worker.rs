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

struct HardwareUpdate {
    action: Action,
    desktop: Option<(u64, Result<(), String>)>,
}

#[derive(Default)]
pub(crate) struct HardwareIo {
    worker: Option<JoinHandle<HardwareUpdate>>,
    queued: Option<HardwareWork>,
}

impl HardwareIo {
    pub(crate) fn submit(&mut self, effect: Effect) {
        self.queued = match effect {
            Effect::Hardware(HardwareEffect::OpenDesktop { document, root }) => {
                Some(HardwareWork::OpenDesktop { document, root })
            }
            Effect::Hardware(HardwareEffect::LoadProject { root, request }) => {
                Some(HardwareWork::Load {
                    root: Some(root),
                    request,
                })
            }
            Effect::Hardware(HardwareEffect::Project(request)) => {
                Some(HardwareWork::Project(request))
            }
            Effect::Hardware(HardwareEffect::Browse {
                generation,
                directory,
            }) => Some(HardwareWork::Browse {
                generation,
                directory,
            }),
            Effect::Hardware(HardwareEffect::Load(request)) => Some(HardwareWork::Load {
                root: None,
                request,
            }),
            _ => self.queued.take(),
        };
        self.start();
    }

    fn start(&mut self) {
        if self.worker.is_some() {
            return;
        }
        self.worker = self.queued.take().map(|work| {
            tokio::spawn(async move {
                let action = match work {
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
                    HardwareWork::Load { root, request } => {
                        return load_preview(root, request).await;
                    }
                };
                HardwareUpdate {
                    action,
                    desktop: None,
                }
            })
        });
    }

    pub(crate) async fn poll(&mut self, app: &mut App) -> bool {
        if !self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            return false;
        }
        match self.worker.take().expect("finished Hardware worker").await {
            Ok(completed) => {
                let _ = yoctui_model::update(app, completed.action);
                if let Some((generation, result)) = completed.desktop
                    && app
                        .hardware
                        .viewer
                        .as_ref()
                        .is_some_and(|viewer| viewer.generation == generation)
                {
                    let _ = yoctui_model::update(
                        app,
                        Action::Hardware(HardwareAction::DesktopOpened { result }),
                    );
                }
            }
            Err(error) => {
                let generation = app
                    .hardware
                    .viewer
                    .as_ref()
                    .map_or(0, |viewer| viewer.generation);
                let _ = yoctui_model::update(
                    app,
                    Action::Hardware(HardwareAction::PreviewFailed {
                        generation,
                        message: format!("Hardware worker failed: {error}"),
                    }),
                );
            }
        }
        self.start();
        true
    }
}

async fn load_preview(root: Option<PathBuf>, request: HardwareLoadRequest) -> HardwareUpdate {
    let generation = request.generation;
    // Before either viewer sees a project's PDF, validate its containment.
    let validated = if let Some(root) = &root {
        let root = root.clone();
        let path = request.document.path.clone();
        tokio::task::spawn_blocking(move || projects::validate_preview(&root, &path))
            .await
            .map_err(anyhow::Error::from)
            .flatten()
    } else {
        Ok(())
    };
    let (preview, desktop) = match validated {
        Err(error) => (Err(error), None),
        Ok(())
            if request.pdf_load == HardwarePdfLoad::DesktopAndText
                && request.document.kind == HardwareDocumentKind::Pdf
                && desktop::session_available() =>
        {
            let open = desktop::open(request.document.clone(), root);
            let (preview, launch) = tokio::join!(load_document(request), open);
            (
                preview,
                Some((generation, launch.map_err(|error| format!("{error:#}")))),
            )
        }
        Ok(()) => (load_document(request).await, None),
    };
    let action = Action::Hardware(match preview {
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
    });
    HardwareUpdate { action, desktop }
}
