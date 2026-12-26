use crate::abi::{HostApi, Overlay, BLOCK_MOUSE, MOUSE_LEFT, MOUSE_RIGHT};
use leonida_core::config::{ChannelDisplayMode, LeonidaConfig};
use leonida_core::placement::{Bounds, Edit, LayoutEditor, LyricsViewport, Pointer, RadioViewport};

#[derive(Default)]
pub(super) struct Editor {
    layout: LayoutEditor,
    owns_mouse: bool,
}

impl Editor {
    pub fn release(&mut self, host: &HostApi, panel_open: bool) {
        self.layout.cancel();
        if self.owns_mouse {
            (host.input.set_cursor_visible)(host.input.ctx, false);
            if !panel_open {
                (host.input.focus)(host.input.ctx, false);
            }
            self.owns_mouse = false;
        }
    }

    pub fn update(
        &mut self,
        host: &HostApi,
        cfg: &LeonidaConfig,
        (w, h): (f32, f32),
        editing: bool,
        panel_open: bool,
    ) -> (Option<(f32, f32)>, Edit) {
        let input = host.input;
        let Some(buttons) = host.input_more.mouse_buttons.filter(|_| {
            editing
                && w >= 16.0
                && h >= 16.0
                && (input.window_focused)()
                && (input.focus)(input.ctx, true)
        }) else {
            self.release(host, panel_open);
            return (None, Edit::Idle);
        };
        if !self.owns_mouse {
            (input.set_cursor_visible)(input.ctx, true);
            self.owns_mouse = true;
        }
        let (mut x, mut y) = (0.0, 0.0);
        if !unsafe { (input.pointer_pos)(&mut x, &mut y) } {
            self.release(host, false);
            return (None, Edit::Idle);
        }
        (input.block_title)(input.ctx, BLOCK_MOUSE);
        let buttons = unsafe { buttons(host.input_more.ctx) };
        let pointer = Pointer {
            x: x / w,
            y: y / h,
            left: buttons & MOUSE_LEFT != 0,
            right: buttons & MOUSE_RIGHT != 0,
        };
        let edit = self.layout.update_preview(cfg, pointer, (w, h));
        (pointer.cursor(), edit)
    }
}

pub(super) fn draw(overlay: &Overlay, cfg: &LeonidaConfig) {
    let (w, h, scale) = (overlay.width, overlay.height, cfg.render.ui_scale);
    let frame = |rect: Bounds| {
        let mint = [0.44, 0.90, 0.81, 0.94];
        overlay.outline(
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            mint,
            6.0,
            1.5,
        );
        overlay.rect(
            (rect.left + rect.right) * 0.5 - 15.0,
            rect.top + 3.0,
            30.0,
            3.0,
            mint,
            1.5,
        );
    };
    if cfg.music.display != ChannelDisplayMode::Off {
        frame(
            LyricsViewport::new(w, h, scale, &cfg.music, cfg.music.show_header_card, true).bounds(),
        );
    }
    if cfg.radio.display != ChannelDisplayMode::Off {
        frame(RadioViewport::new(w, h, scale, &cfg.radio));
    }
    if cfg.police.display != ChannelDisplayMode::Off && cfg.police.show_caption {
        frame(Bounds::dispatch(w, h, scale, cfg));
    }
}
