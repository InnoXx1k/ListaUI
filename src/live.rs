//! Snow and fireflies over the wallpaper. The graphics card draws them and
//! they stop as soon as a window covers the desktop.

use crate::model::Model;
use crate::screens::Screen;
use crate::settings::Live;
use crate::windows_list;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;

#[derive(Default)]
pub struct Snowfall {
    layers: Vec<Layer>,
    effect: Option<Live>,
    screens: Vec<Screen>,
}

impl Snowfall {
    /// `windows` are all open windows. While `paused`, nothing moves.
    pub fn update(
        &mut self,
        screens: &[Screen],
        windows: &[HWND],
        model: &Model,
        paused: bool,
    ) -> Result<()> {
        let effect = model.settings.live;
        if self.effect != Some(effect) || self.screens != screens {
            self.layers.clear();
            self.effect = Some(effect);
            self.screens = screens.to_vec();
            if effect != Live::Off {
                for screen in screens {
                    self.layers.push(Layer::new(*screen, effect)?);
                }
            }
        }
        for layer in &mut self.layers {
            let covers = |window: &HWND| {
                windows_list::covers_desktop(*window) && layer.screen.contains_window(*window)
            };
            layer.show(!paused && !windows.iter().any(covers));
        }
        Ok(())
    }

    /// One picture. A lost graphics card starts everything again.
    pub fn draw(&mut self) -> Result<()> {
        for layer in self.layers.iter_mut().filter(|layer| layer.visible) {
            if let Err(error) = layer.draw() {
                let lost = [
                    DXGI_ERROR_DEVICE_REMOVED,
                    DXGI_ERROR_DEVICE_RESET,
                    D2DERR_RECREATE_TARGET,
                ];
                if !lost.contains(&error.code()) {
                    return Err(error);
                }
                self.effect = None;
                break;
            }
        }
        Ok(())
    }
}

/// A window under all the others that lets clicks through to the desktop.
struct Layer {
    hwnd: HWND,
    screen: Screen,
    effect: Live,
    visible: bool,
    start: Instant,
    context: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    chain: IDXGISwapChain1,
    /// Keep the picture in the window.
    _composition: (
        IDCompositionDevice,
        IDCompositionTarget,
        IDCompositionVisual,
    ),
}

impl Layer {
    fn new(screen: Screen, effect: Live) -> Result<Self> {
        let rect = screen.rect;
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        unsafe {
            let hwnd = window(rect)?;
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device: ID3D11Device = device.expect("a created device");
            let device: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = device.GetAdapter()?.GetParent()?;
            let description = DXGI_SWAP_CHAIN_DESC1 {
                Width: width as u32,
                Height: height as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let chain = factory.CreateSwapChainForComposition(&device, &description, None)?;

            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let context = factory
                .CreateDevice(&device)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let buffer: IDXGISurface = chain.GetBuffer(0)?;
            let look = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = context.CreateBitmapFromDxgiSurface(&buffer, Some(&look))?;
            context.SetTarget(&bitmap);
            let white = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let brush = context.CreateSolidColorBrush(&white, None)?;

            let composition: IDCompositionDevice = DCompositionCreateDevice(&device)?;
            let target = composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = composition.CreateVisual()?;
            visual.SetContent(&chain)?;
            target.SetRoot(&visual)?;
            composition.Commit()?;
            Ok(Self {
                hwnd,
                screen,
                effect,
                visible: false,
                start: Instant::now(),
                context,
                brush,
                chain,
                _composition: (composition, target, visual),
            })
        }
    }

    fn show(&mut self, visible: bool) {
        if visible != self.visible {
            self.visible = visible;
            let command = if visible { SW_SHOWNA } else { SW_HIDE };
            let _ = unsafe { ShowWindow(self.hwnd, command) };
        }
        if visible {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            // Under the widgets, but still above the desktop itself.
            // Fails only for a window that is gone, and ours is not.
            let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags) };
        }
    }

    fn draw(&mut self) -> Result<()> {
        let rect = self.screen.rect;
        let size = (
            (rect.right - rect.left) as f32,
            (rect.bottom - rect.top) as f32,
        );
        let time = self.start.elapsed().as_secs_f32();
        unsafe {
            self.context.BeginDraw();
            self.context.Clear(None);
            // Larger screens have more of them.
            let count = (size.0 / self.screen.scale / 11.0) as u32;
            for index in 0..count {
                match self.effect {
                    Live::Snow => self.snowflake(index, time, size),
                    _ if index < count / 4 => self.firefly(index, time, size),
                    _ => {}
                }
            }
            self.context.EndDraw(None, None)?;
            self.chain.Present(0, DXGI_PRESENT(0)).ok()
        }
    }

    /// Each flake falls again and again along its own path.
    fn snowflake(&self, index: u32, time: f32, (width, height): (f32, f32)) {
        let random = |salt| random(index, salt);
        let near = random(1);
        let speed = (18.0 + 42.0 * near) * self.screen.scale;
        let fallen = random(2) * (height + 40.0) + time * speed;
        let y = fallen % (height + 40.0) - 20.0;
        let swing = (time * (0.3 + 0.5 * random(3)) + random(4) * 6.3).sin();
        let x = random(5) * width + swing * 24.0 * self.screen.scale;
        let radius = (0.9 + 2.2 * near * near) * self.screen.scale;
        self.dot((x, y), radius, [1.0, 1.0, 1.0], 0.35 + 0.45 * near);
    }

    /// Wanders low over the ground and slowly blinks.
    fn firefly(&self, index: u32, time: f32, (width, height): (f32, f32)) {
        let random = |salt| random(index, salt);
        let scale = self.screen.scale;
        let wave = |salt: u32, slow: f32| {
            (time * (0.12 + 0.2 * random(salt)) * slow + random(salt + 1) * 6.3).sin()
        };
        let x = random(1) * width + (wave(10, 1.0) * 90.0 + wave(12, 2.3) * 30.0) * scale;
        let low = 0.52 + 0.42 * random(2);
        let y = low * height + (wave(14, 1.4) * 40.0 + wave(16, 2.9) * 14.0) * scale;
        let blink = (time * (0.5 + 0.6 * random(3)) + random(4) * 6.3).sin();
        let light = (blink * 1.3 + 0.35).clamp(0.0, 1.0);
        let radius = (1.1 + 1.1 * random(5)) * scale;
        for (size, power) in [(6.0, 0.05), (3.6, 0.10), (2.0, 0.22)] {
            self.dot((x, y), radius * size, [1.0, 0.85, 0.42], power * light);
        }
        self.dot((x, y), radius, [1.0, 0.97, 0.78], 0.95 * light);
    }

    fn dot(&self, (x, y): (f32, f32), radius: f32, [r, g, b]: [f32; 3], a: f32) {
        let circle = D2D1_ELLIPSE {
            point: Vector2 { x, y },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.brush.SetColor(&D2D1_COLOR_F { r, g, b, a });
            self.context.FillEllipse(&circle, &self.brush);
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// The same number from 0 to 1 every time.
fn random(index: u32, salt: u32) -> f32 {
    let mut value = index.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    value = (value ^ value >> 15).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ value >> 12).wrapping_mul(0x297A_2D39);
    (value ^ value >> 15) as f32 / u32::MAX as f32
}

fn window(rect: RECT) -> Result<HWND> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let name = w!("ListaLive");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: name,
            ..Default::default()
        };
        // Fails when it is already registered, creating the window then works.
        RegisterClassW(&class);
        let style = WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            style,
            name,
            None,
            WS_POPUP,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            None,
            None,
            Some(instance),
            None,
        )?;
        // A layered window stays invisible until it gets its opacity.
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        Ok(hwnd)
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
