//! Connection to the compositor: bind the protocols and turn their events into
//! calls on `App`. No logic here, just wiring.

use std::time::Duration;

use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_registry, wl_seat, wl_shm, wl_shm_pool,
        wl_surface,
    },
    Connection, Dispatch, EventQueue, QueueHandle, WEnum,
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2 as grab_v2, zwp_input_method_manager_v2 as imm_v2,
    zwp_input_method_v2 as im_v2, zwp_input_popup_surface_v2 as popup_v2,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as vkm_v1, zwp_virtual_keyboard_v1 as vk_v1,
};

use crate::app::App;
use crate::keyboard::Modifiers;
use crate::popup::Popup;

/// Connects to the compositor and builds the `App` with every object it needs.
pub fn connect(hold_delay: Duration) -> Result<(Connection, EventQueue<App>, App), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland connection: {e}"))?;

    let (globals, queue) =
        registry_queue_init::<App>(&conn).map_err(|e| format!("registry: {e}"))?;

    let qh = queue.handle();

    let bind_err = |what: &'static str| move |e| format!("{what}: {e}");

    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).map_err(bind_err("wl_seat"))?;

    let compositor: wl_compositor::WlCompositor = globals
        .bind(&qh, 4..=6, ())
        .map_err(bind_err("wl_compositor"))?;

    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).map_err(bind_err("wl_shm"))?;

    let im_manager: imm_v2::ZwpInputMethodManagerV2 = globals
        .bind(&qh, 1..=1, ())
        .map_err(bind_err("the compositor does not support input-method-v2"))?;

    let vk_manager: vkm_v1::ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(
        bind_err("the compositor does not support virtual-keyboard-v1"),
    )?;

    let input_method = im_manager.get_input_method(&seat, &qh, ());
    let virtual_keyboard = vk_manager.create_virtual_keyboard(&seat, &qh, ());
    let surface = compositor.create_surface(&qh, ());
    let popup_role = input_method.get_input_popup_surface(&surface, &qh, ());
    let popup = Popup::new(qh.clone(), shm, surface, popup_role);

    let app = App::new(qh, input_method, virtual_keyboard, popup, hold_delay);
    Ok((conn, queue, app))
}

// ── Objects whose events we don't care about ──

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_seat::WlSeat);
delegate_noop!(App: ignore imm_v2::ZwpInputMethodManagerV2);
delegate_noop!(App: ignore popup_v2::ZwpInputPopupSurfaceV2);
delegate_noop!(App: ignore vkm_v1::ZwpVirtualKeyboardManagerV1);
delegate_noop!(App: ignore vk_v1::ZwpVirtualKeyboardV1);

// ── Popup ──

impl Dispatch<wl_buffer::WlBuffer, ()> for App {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Each image uses a fresh buffer; once the compositor is done with it, free it.
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for App {
    fn event(
        app: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            app.on_scale_changed(factor);
        }
    }
}

// ── Input method ──

impl Dispatch<im_v2::ZwpInputMethodV2, ()> for App {
    fn event(
        app: &mut Self,
        _: &im_v2::ZwpInputMethodV2,
        event: im_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            im_v2::Event::Activate => app.on_activate(),
            im_v2::Event::Deactivate => app.on_deactivate(),
            im_v2::Event::Done => app.on_done(),
            im_v2::Event::Unavailable => app.on_unavailable(),
            _ => {}
        }
    }
}

impl Dispatch<grab_v2::ZwpInputMethodKeyboardGrabV2, ()> for App {
    fn event(
        app: &mut Self,
        _: &grab_v2::ZwpInputMethodKeyboardGrabV2,
        event: grab_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            grab_v2::Event::Keymap { format, fd, size } => {
                let format = match format {
                    WEnum::Value(v) => v as u32,
                    WEnum::Unknown(u) => u,
                };
                app.on_keymap(format, fd, size);
            }
            grab_v2::Event::Key {
                time, key, state, ..
            } => {
                let pressed = matches!(state, WEnum::Value(wl_keyboard::KeyState::Pressed));
                app.on_key(time, key, pressed);
            }
            grab_v2::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                app.on_modifiers(Modifiers {
                    depressed: mods_depressed,
                    latched: mods_latched,
                    locked: mods_locked,
                    group,
                });
            }
            _ => {}
        }
    }
}
