use super::*;

impl InteractiveRuntime {
    pub(super) async fn handle_terminal_event(&mut self) -> Result<bool> {
        let terminal_event = if let Some(event) = self.pending_terminal_event.take() {
            event
        } else {
            let ready = event::poll(crate::render_scheduler::terminal_event_wait(
                &self.app,
                self.frame_interval,
            ));
            // Handle a hangup racing the timed poll as a normal detach.
            #[cfg(unix)]
            if terminal_disconnected()? {
                return Ok(false);
            }
            if !ready? {
                return Ok(false);
            }
            event::read()?
        };
        if matches!(&terminal_event, Event::Key(key) if key.kind != event::KeyEventKind::Release)
            || matches!(terminal_event, Event::Paste(_))
            || matches!(&terminal_event, Event::Mouse(mouse) if matches!(mouse.kind, event::MouseEventKind::Down(_)))
        {
            self.command_io.input_generation = self.command_io.input_generation.wrapping_add(1);
        }
        self.render_scheduler.invalidate(RenderCause::Input);
        if terminal_event_requires_full_redraw(&terminal_event) {
            self.terminal.clear()?;
            return Ok(true);
        }
        if self.send_queued_terminal_text(&terminal_event)? {
            return Ok(true);
        }
        match terminal_event {
            Event::Paste(text) => {
                self.handle_paste(text)?;
                Ok(true)
            }
            Event::Mouse(mouse) => {
                self.handle_mouse(mouse).await?;
                Ok(true)
            }
            Event::Key(key) => self.handle_key(key).await,
            _ => Ok(false),
        }
    }

    fn send_queued_terminal_text(&mut self, first: &Event) -> Result<bool> {
        let Some(key) = terminal_text_key(first) else {
            return Ok(false);
        };
        if self.prefix_state.pending()
            || self.daemon_runtime.is_none()
            || self.app.operation_display.list_open
        {
            return Ok(false);
        }
        let Some(mut effect @ Effect::Terminal(yoctui_model::TerminalEffect::Input { .. })) =
            terminal_workspace::terminal_writer_key_effect(&self.app, key)
        else {
            return Ok(false);
        };
        let Effect::Terminal(yoctui_model::TerminalEffect::Input { bytes, .. }) = &mut effect
        else {
            unreachable!("writer key effect is terminal input");
        };
        // Drain ready text in bounded bursts. A shortcut, resize, or paste
        // keeps its position after the preceding text and goes through normal routing.
        for _ in 1..32 {
            if !event::poll(Duration::ZERO)? {
                break;
            }
            let pending = event::read()?;
            let Some(key) = terminal_text_key(&pending) else {
                self.pending_terminal_event = Some(pending);
                break;
            };
            if let event::KeyCode::Char(character) = key.code {
                bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        let _ = submit_daemon_effect(&mut self.daemon_runtime, &mut self.app, &effect);
        Ok(true)
    }
}

fn terminal_text_key(event: &Event) -> Option<event::KeyEvent> {
    let Event::Key(key) = event else {
        return None;
    };
    (matches!(key.code, event::KeyCode::Char(character) if !character.is_control())
        && key
            .modifiers
            .difference(event::KeyModifiers::SHIFT)
            .is_empty()
        && key.kind != event::KeyEventKind::Release)
        .then_some(*key)
}
