//! The popup's Wayland surface (`zwp_input_popup_surface_v2`): the compositor places
//! it next to the text cursor. This only uploads the image drawn by `render.rs`.

use std::fs::File;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};

use wayland_client::protocol::{wl_shm, wl_surface};
use wayland_client::QueueHandle;
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_popup_surface_v2::ZwpInputPopupSurfaceV2;

use crate::app::App;
use crate::picker::Picker;
use crate::render;

const BYTES_PER_PIXEL: usize = 4;

pub struct Popup {
    qh: QueueHandle<App>,
    shm: wl_shm::WlShm,
    surface: wl_surface::WlSurface,
    /// Must be kept alive: it's what turns `surface` into a popup.
    _role: ZwpInputPopupSurfaceV2,
    /// Output scale (2 on HiDPI) as reported by the compositor.
    scale: i32,
}

impl Popup {
    pub fn new(
        qh: QueueHandle<App>,
        shm: wl_shm::WlShm,
        surface: wl_surface::WlSurface,
        role: ZwpInputPopupSurfaceV2,
    ) -> Self {
        Self { qh, shm, surface, _role: role, scale: 2 }
    }

    /// Sets the scale. Returns `true` if it changed (needs a redraw).
    pub fn set_scale(&mut self, scale: i32) -> bool {
        let changed = scale != self.scale;
        self.scale = scale;
        changed
    }

    pub fn show(&self, picker: &Picker) {
        if let Err(e) = self.try_show(picker) {
            eprintln!("no-tengo-enie: could not draw the popup: {e}");
        }
    }

    pub fn hide(&self) {
        self.surface.attach(None, 0, 0);
        self.surface.commit();
    }

    fn try_show(&self, picker: &Picker) -> Result<(), Box<dyn std::error::Error>> {
        let scale = self.scale.max(1);
        let mut image = render::draw(picker.candidates(), picker.selected(), scale)?;
        let (width, height) = (image.width(), image.height());
        let src_stride = image.stride() as usize;
        let pixels = image.data()?;

        // Copy the image into shared memory row by row (cairo may pad the end of
        // each row; wl_shm wants it tightly packed).
        let stride = width as usize * BYTES_PER_PIXEL;
        let size = stride * height as usize;
        let file = memfd(size)?;
        // SAFETY: the memfd is ours and nobody else has seen it yet.
        let mut map = unsafe { memmap2::MmapMut::map_mut(&file)? };
        for row in 0..height as usize {
            let src = &pixels[row * src_stride..][..stride];
            map[row * stride..][..stride].copy_from_slice(src);
        }
        drop(map);

        let pool = self.shm.create_pool(file.as_fd(), size as i32, &self.qh, ());
        let buffer = pool.create_buffer(
            0,
            width,
            height,
            stride as i32,
            wl_shm::Format::Argb8888,
            &self.qh,
            (),
        );
        pool.destroy();

        self.surface.set_buffer_scale(scale);
        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage_buffer(0, 0, width, height);
        self.surface.commit();
        Ok(())
    }
}

/// Anonymous in-memory file of the given size.
fn memfd(size: usize) -> std::io::Result<File> {
    // SAFETY: FFI call with a valid C string name.
    let fd = unsafe { libc::memfd_create(c"no-tengo-enie".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh descriptor owned only by us.
    let file = File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    file.set_len(size as u64)?;
    Ok(file)
}
