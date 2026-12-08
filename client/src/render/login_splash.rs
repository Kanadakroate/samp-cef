use super::login_state::{self, Frame, LoginScreen};
use client_api::gta::matrix::CRect;
use client_api::gta::rw::{
    self,
    rwcore::{RwRaster, RwTexture},
    rwplcore::{RENDERSTATETEXTUREFILTER, RwRGBA},
};
use client_api::gta::sprite::Sprite;
use parking_lot::Mutex;
use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::time::Instant;

static SCREEN: Mutex<LoginScreen> = Mutex::new(LoginScreen::Idle);

pub fn connecting(addr: SocketAddr) -> bool {
    login_state::is_public_server(addr) && SCREEN.lock().begin(Instant::now())
}

pub fn opened(id: u32, generation: u32, url: &str, hidden: bool, focused: bool) {
    if login_state::is_login_probe(id, generation, url, hidden, focused) {
        SCREEN.lock().observe(generation, Instant::now());
    }
}

pub fn closing(id: u32, matches: impl FnOnce(u32) -> bool) {
    if id != login_state::PROBE {
        return;
    }
    let mut screen = SCREEN.lock();
    if let Some(generation) = screen.generation()
        && matches(generation)
    {
        screen.close(generation, Instant::now());
    }
}

pub fn cancel() {
    *SCREEN.lock() = LoginScreen::Finished;
}
pub fn new_session() {
    *SCREEN.lock() = LoginScreen::Idle;
}

// All textures belong to CSprite2d and are released with their sprites on the render thread.
fn bitmap(width: usize, height: usize, bgra: &[u8]) -> Option<Sprite> {
    let row = width * 4;
    if bgra.len() != row * height {
        return None;
    }
    unsafe {
        let raster = RwRaster::new(width as i32, height as i32).as_mut()?;
        let pixels = raster.lock(0);
        if pixels.is_null() {
            raster.destroy();
            return None;
        }
        if raster.stride < row as i32 || raster.height < height as i32 || raster.depth != 32 {
            raster.unlock();
            raster.destroy();
            return None;
        }
        for (y, source) in bgra.chunks_exact(row).enumerate() {
            std::ptr::copy_nonoverlapping(
                source.as_ptr(),
                pixels.add(y * raster.stride as usize),
                row,
            );
        }
        raster.unlock();
        let texture = RwTexture::new(raster);
        if texture.is_null() {
            raster.destroy();
            return None;
        }
        let mut sprite = Sprite::new();
        sprite.set_texture(texture);
        Some(sprite)
    }
}

struct Artwork {
    background: Sprite,
    logo: Sprite,
    dot: Sprite,
}

impl Artwork {
    fn new() -> Option<Self> {
        let mut backdrop = Vec::with_capacity(128 * 72 * 4);
        for y in 0..72 {
            for x in 0..128 {
                let dx = (x as f32 - 63.5) / 47.0;
                let dy = (y as f32 - 37.0) / 31.0;
                let light = (-(dx * dx + dy * dy)).exp();
                backdrop.extend_from_slice(&[
                    (15.0 + 5.0 * light) as u8,
                    (12.0 + 9.0 * light) as u8,
                    (11.0 + 21.0 * light) as u8,
                    255,
                ]);
            }
        }
        let mut disc = [255; 16 * 16 * 4];
        for (i, pixel) in disc.chunks_exact_mut(4).enumerate() {
            let r = ((i % 16) as f32 - 7.5).hypot((i / 16) as f32 - 7.5);
            pixel[3] = ((7.7 - r).clamp(0.0, 1.0) * 255.0) as u8;
        }
        Some(Self {
            background: bitmap(128, 72, &backdrop)?,
            logo: bitmap(512, 512, include_bytes!("assets/login-logo.bgra"))?,
            dot: bitmap(16, 16, &disc)?,
        })
    }

    fn draw(&mut self, w: f32, h: f32, frame: Frame) {
        fn rect(x: f32, y: f32, w: f32, h: f32) -> CRect {
            CRect {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            }
        }
        let white = |opacity: f32| RwRGBA {
            red: 255,
            green: 255,
            blue: 255,
            alpha: (opacity * 255.0).round() as u8,
        };
        let old_filter = rw::render_state(RENDERSTATETEXTUREFILTER);
        rw::set_render_state(RENDERSTATETEXTUREFILTER, 2); // rwFILTERLINEAR
        let side = w.min(h);
        let size = side * 0.62;
        let pulse = 0.88 + 0.12 * (frame.seconds * TAU / 2.6).cos();
        self.background
            .draw(rect(0.0, 0.0, w, h), white(frame.opacity));
        self.logo.draw(
            rect((w - size) * 0.5, (h - size) * 0.5, size, size),
            white(frame.opacity * pulse),
        );
        let radius = (side * 0.015).clamp(8.0, 22.0);
        let inset = (side * 0.036).max(16.0) + radius;
        let diameter = radius * 0.4;
        for i in 0..10 {
            let angle = TAU * (frame.seconds / 1.1 + i as f32 / 10.0);
            let x = w - inset + angle.cos() * radius - diameter / 2.0;
            let y = h - inset + angle.sin() * radius - diameter / 2.0;
            let alpha = frame.opacity * (0.14 + 0.86 * i as f32 / 9.0);
            self.dot.draw(
                rect(x, y, diameter, diameter),
                RwRGBA {
                    red: 255,
                    green: 154,
                    blue: 91,
                    alpha: (255.0 * alpha) as u8,
                },
            );
        }
        rw::set_render_state(RENDERSTATETEXTUREFILTER, old_filter);
    }
}

#[derive(Default)]
pub(super) struct Painter {
    artwork: Option<Artwork>,
    suspended: bool,
}

impl Painter {
    pub fn suspend(&mut self) {
        self.artwork = None;
        self.suspended = true;
    }
    pub fn resume(&mut self) {
        self.suspended = false;
    }
    pub fn draw(&mut self, paused: bool) {
        let frame = SCREEN.lock().frame(Instant::now(), || {
            client_api::samp::inputs::Dialog::get().is_some_and(|dialog| dialog.m_bIsActive != 0)
        });
        let Some(frame) = frame else {
            self.artwork = None;
            return;
        };
        if self.suspended || paused {
            return;
        }
        let [w, h] = crate::utils::client_rect();
        if w == 0 || h == 0 {
            return;
        }
        if self.artwork.is_none() {
            self.artwork = Artwork::new();
            if self.artwork.is_none() {
                tracing::warn!("login artwork unavailable on this device");
                cancel();
                return;
            }
        }
        if let Some(artwork) = self.artwork.as_mut() {
            artwork.draw(w as f32, h as f32, frame);
        }
    }
}
