//! The minimap in a window of its own: a window of Windows on its own thread, drawn there by the video card out of the engine's picture
//! (play/surface.rs), and shown by Windows itself (DirectComposition surfaces, no swap chain).
//!
//! Why so: every swap chain of the program shares one thread in egui and one count in a frame limit of the video card's driver. With 60 a
//! second allowed, two windows of egui had 60 between them. A composition surface is not presented by the program at all, so neither the limit
//! nor the client's own window waits for it, and it does not wait for them.
//!
//! The client (engine_map.rs) reads what was done here (`State`) in its next picture.

use crate::egui;
use crate::engine_map::{there, Go, ONCE};
use crate::map_facts::{self, Facts, Mark, Part};
use hots_play::play::surface::{look::Map, Picture, Ring, Shared, SLOTS};
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{CloseHandle, BOOL, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12Resource};
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory4, IDXGISurface};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Posted to the window: the engine has made a picture; the client closes the window; `State::on_top` was changed by the client.
const PICTURE: u32 = WM_APP;
const LEAVE: u32 = WM_APP + 1;
const TOP: u32 = WM_APP + 2;
const SMALLEST: i32 = 160;
const PIN: f32 = 32.0;

/// The window there is (0: none), and that it knows of a picture it has not taken yet.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TOLD: AtomicBool = AtomicBool::new(false);

fn handle(window: isize) -> HWND {
    HWND(window as *mut _)
}
fn post(message: u32) {
    let window = WINDOW.load(Ordering::Acquire);
    if window != 0 {
        unsafe {
            let _ = PostMessageW(handle(window), message, WPARAM(0), LPARAM(0));
        }
    }
}
/// The engine has made a picture (called on its thread).
pub fn wake() {
    if WINDOW.load(Ordering::Relaxed) != 0 && !TOLD.swap(true, Ordering::AcqRel) {
        post(PICTURE);
    }
}

/// What the client and the window know of each other.
#[derive(Default)]
pub struct State {
    /// The place of the window and the size of what is in it, in the screen's pixels.
    pub at: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
    pub on_top: bool,
    /// The view is the client's: its outline is drawn.
    pub free: bool,
    pub went: Vec<Go>,
    /// What the map tells besides (map_facts.rs), and the heroes' pictures by player: `FACE` pixels across, their alpha multiplied in.
    pub facts: Arc<Facts>,
    pub faces: [Option<Arc<Vec<u8>>>; 11],
    /// The place of the world under the pointer.
    pub under: Option<[f32; 2]>,
    /// The user has closed it.
    pub closed: bool,
    pub error: Option<String>,
    /// The height of the map in it, in pixels.
    pub height: f32,
    pub painted: u32,
    /// Milliseconds of its last picture, from the engine's word to the handing over to Windows.
    pub took: f32,
}
pub struct Window {
    state: Arc<Mutex<State>>,
    leave: Arc<AtomicBool>,
}
impl Window {
    /// `device`: the client's own, whose textures the engine draws into. `state`: as it was left.
    pub fn open(shared: Arc<Shared>, device: ID3D12Device, context: egui::Context, state: State) -> Self {
        let state = Arc::new(Mutex::new(state));
        let leave = Arc::new(AtomicBool::new(false));
        let main = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }.0 as isize;
        let (own, gone) = (state.clone(), leave.clone());
        let _ = std::thread::Builder::new().name("minimap window".to_owned()).spawn(move || {
            if let Err(error) = run(shared, device, context.clone(), own.clone(), gone, main) {
                lock(&own).error = Some(error.to_string());
                context.request_repaint_after_for(ONCE, egui::ViewportId::ROOT);
            }
        });
        Self { state, leave }
    }
    pub fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }
    pub fn put_on_top(&self, on: bool) {
        self.state().on_top = on;
        post(TOP);
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.leave.store(true, Ordering::Release);
        post(LEAVE);
    }
}
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// All that belongs to the window's thread.
struct Own {
    window: HWND,
    /// The client's own window.
    main: HWND,
    shared: Arc<Shared>,
    state: Arc<Mutex<State>>,
    context: egui::Context,
    device: ID3D12Device,
    opener: ID3D11Device1,
    painter: ID2D1DeviceContext,
    composition: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual2,
    surface: Option<(IDCompositionSurface, [u32; 2])>,
    writer: IDWriteFactory,
    icons: IDWriteTextFormat,
    words: IDWriteTextFormat,
    /// By the size in quarters of a pixel, and whether it is bold.
    formats: HashMap<(u32, bool), IDWriteTextFormat>,
    faces: [Option<(Arc<Vec<u8>>, ID2D1Bitmap1)>; 11],
    ring: Option<Arc<Ring>>,
    bitmaps: [Option<ID2D1Bitmap1>; SLOTS],
    /// The picture that is shown: held until the next one is.
    shown: Option<Picture>,
    pointer: Option<[f32; 2]>,
    /// The left button went down on the map and has not come up yet.
    held: bool,
    /// The window that had the keys before a press on this one's frame.
    before: HWND,
}
thread_local! {
    static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
}

fn run(shared: Arc<Shared>, device: ID3D12Device, context: egui::Context, state: Arc<Mutex<State>>, leave: Arc<AtomicBool>, main: isize) -> Result<()> {
    const CLASS: PCWSTR = w!("TankFieldMinimap");
    unsafe {
        let program = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(told),
            hInstance: program.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class); // 0 when the window was open before: the class is still there
        let (at, size, on_top) = {
            let state = lock(&state);
            (state.at.filter(|at| crate::engine_map::on_a_screen(*at)), state.size, state.on_top)
        };
        let (x, y) = at.map_or((CW_USEDEFAULT, CW_USEDEFAULT), |at| (at[0] as i32, at[1] as i32));
        let more = WS_EX_NOREDIRECTIONBITMAP | if on_top { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) };
        let window = CreateWindowExW(more, CLASS, &HSTRING::from(crate::engine_map::TITLE), WS_OVERLAPPEDWINDOW, x, y, 480, 420, None, None, program, None)?;
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        // the scale of the screen it stands on is known now
        let dpi = GetDpiForWindow(window);
        let [width, height] = size.unwrap_or([480.0, 420.0].map(|side| side * dpi as f32 / 96.0));
        let mut frame = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
        AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, false, more, dpi)?;
        SetWindowPos(window, None, 0, 0, frame.right - frame.left, frame.bottom - frame.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE)?;
        let mut own = make(window, handle(main), shared, device, context, state).inspect_err(|_| {
            let _ = DestroyWindow(window);
        })?;
        like_the_client(&own);
        own.next();
        own.paint()?;
        OWN.with(|cell| *cell.borrow_mut() = Some(own));
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        WINDOW.store(window.0 as isize, Ordering::Release);
        if leave.load(Ordering::Acquire) {
            let _ = DestroyWindow(window);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = WINDOW.compare_exchange(window.0 as isize, 0, Ordering::AcqRel, Ordering::Relaxed);
        OWN.with(|cell| cell.borrow_mut().take());
    }
    Ok(())
}
/// The icon of the client's own window.
fn like_the_client(own: &Own) {
    unsafe {
        for kind in [ICON_SMALL, ICON_BIG] {
            let mut icon = 0;
            SendMessageTimeoutW(own.main, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut icon));
            if icon != 0 {
                SendMessageW(own.window, WM_SETICON, WPARAM(kind as usize), LPARAM(icon as isize));
            }
        }
    }
}
unsafe fn make(window: HWND, main: HWND, shared: Arc<Shared>, device: ID3D12Device, context: egui::Context, state: Arc<Mutex<State>>) -> Result<Own> {
    // a Direct3D 11 device on the client's video card: Direct2D draws with it into the surfaces Windows shows
    let adapter: IDXGIAdapter = CreateDXGIFactory1::<IDXGIFactory4>()?.EnumAdapterByLuid(device.GetAdapterLuid())?;
    let mut made: Option<ID3D11Device> = None;
    D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut made), None, None)?;
    let opener: ID3D11Device1 = made.ok_or_else(windows::core::Error::from_win32)?.cast()?;
    let drawing = D2D1CreateDevice(&opener.cast::<IDXGIDevice>()?, None)?;
    let painter = drawing.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
    let composition: IDCompositionDesktopDevice = DCompositionCreateDevice2(&drawing)?;
    let target = composition.CreateTargetForHwnd(window, true)?;
    let visual = composition.CreateVisual()?;
    target.SetRoot(&visual)?;
    let writer: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
    let format = |font: PCWSTR, size: f32| {
        writer.CreateTextFormat(font, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))
    };
    let scale = GetDpiForWindow(window) as f32 / 96.0;
    let (icons, words) = (format(w!("Segoe MDL2 Assets"), 16.0 * scale)?, format(w!("Segoe UI"), 13.0 * scale)?);
    icons.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    words.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
    for format in [&icons, &words] {
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    }
    Ok(Own {
        window, main, shared, state, context, device, opener, painter, composition, _target: target, visual, surface: None, writer, icons, words, formats: HashMap::new(), faces: Default::default(), ring: None,
        bitmaps: Default::default(), shown: None, pointer: None, held: false, before: HWND::default(),
    })
}

impl Own {
    /// Takes the engine's newest picture, once the video card has finished it.
    fn next(&mut self) -> bool {
        let Some(ring) = self.shared.ring().filter(|ring| ring.minimap.0 > 0) else { return false };
        let same = self.ring.as_ref().is_some_and(|own| Arc::ptr_eq(own, &ring));
        let mut newest: Option<Picture> = None;
        let mut than = self.shown.filter(|_| same).map_or(0, |shown| shown.number);
        while let Some(picture) = ring.take(than, false) {
            than = picture.number;
            if let Some(older) = newest.replace(picture) {
                ring.give(older.slot);
            }
        }
        let Some(picture) = newest else { return false };
        let since = Instant::now();
        while !ring.is_ready(picture.number) {
            if since.elapsed() > Duration::from_millis(100) {
                ring.give(picture.slot);
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.let_go();
        if !same {
            (self.ring, self.bitmaps) = (Some(ring), Default::default());
        }
        self.shown = Some(picture);
        true
    }
    fn let_go(&mut self) {
        if let (Some(ring), Some(shown)) = (&self.ring, self.shown.take()) {
            ring.give(shown.slot);
        }
    }
    /// The engine's picture of the map as Direct2D knows it: the very texture the engine has drawn into.
    unsafe fn bitmap(&mut self) -> Result<Option<ID2D1Bitmap1>> {
        let (Some(ring), Some(shown)) = (&self.ring, self.shown) else { return Ok(None) };
        if self.bitmaps[shown.slot].is_none() {
            let raw = ring.slots[shown.slot].minimap as *mut core::ffi::c_void;
            let Some(theirs) = ID3D12Resource::from_raw_borrowed(&raw) else { return Ok(None) };
            const ALL: u32 = 0x1000_0000; // GENERIC_ALL
            let shared = self.device.CreateSharedHandle(theirs, None, ALL, None)?;
            let ours = self.opener.OpenSharedResource1::<_, ID3D11Texture2D>(shared);
            let _ = CloseHandle(shared);
            let as_it_is = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT(ring.format as i32), alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: ManuallyDrop::new(None),
            };
            self.bitmaps[shown.slot] = Some(self.painter.CreateBitmapFromDxgiSurface(&ours?.cast::<IDXGISurface>()?, Some(&as_it_is))?);
        }
        Ok(self.bitmaps[shown.slot].clone())
    }
    /// The size of what is in the window, in pixels.
    fn inside(&self) -> [f32; 2] {
        let mut rect = RECT::default();
        let _ = unsafe { GetClientRect(self.window, &mut rect) };
        [rect.right as f32, rect.bottom as f32]
    }
    /// The map's sides in the engine's picture of it, and where it lies in the window: as large as its sides allow.
    fn place(&self) -> Option<([f32; 2], [f32; 4])> {
        let ring = self.ring.as_ref()?;
        let sides = [ring.minimap.0 as f32, ring.minimap.1 as f32];
        Some((sides, self.places(sides).0))
    }
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.window) as f32 / 96.0 }
    }
    fn places(&self, sides: [f32; 2]) -> ([f32; 4], Option<[f32; 4]>) {
        let [w, h] = self.inside();
        let shows_a_table = lock(&self.state).facts.shows[Part::Table as usize];
        map_facts::places([0.0, 0.0, w, h], sides, self.scale(), shows_a_table)
    }
    fn pin(&self) -> [f32; 4] {
        let scale = unsafe { GetDpiForWindow(self.window) } as f32 / 96.0;
        let right = self.inside()[0] - 6.0 * scale;
        [right - PIN * scale, 6.0 * scale, right, (6.0 + PIN) * scale]
    }
    unsafe fn paint(&mut self) -> Result<()> {
        let since = Instant::now();
        let [w, h] = self.inside().map(|side| side as u32);
        if w == 0 || h == 0 || IsIconic(self.window).as_bool() {
            return Ok(());
        }
        if self.surface.as_ref().is_none_or(|(_, size)| *size != [w, h]) {
            let surface = self.composition.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE)?;
            self.surface = Some((surface, [w, h]));
        }
        let (bitmap, place) = (self.bitmap()?, self.place());
        let (free, on_top, facts, faces) = {
            let state = lock(&self.state);
            (state.free, state.on_top, state.facts.clone(), state.faces.clone())
        };
        self.take_faces(&faces)?;
        let map = self.shared.talk.layout().map;
        let marks = match (map.as_ref().and_then(|map| Some((map, map.apart?))), place) {
            (Some((map, (from, scale))), Some((sides, place))) => {
                let pixel = |at: [f32; 2]| {
                    let at = crate::engine_map::pixel(map, at);
                    [place[0] + (at[0] - from[0]) * scale / sides[0] * (place[2] - place[0]), place[1] + (at[1] - from[1]) * scale / sides[1] * (place[3] - place[1])]
                };
                map_facts::marks(&facts, place, pixel, self.scale(), self.places(sides).1)
            }
            _ => Vec::new(),
        };
        let Some(surface) = self.surface.as_ref().map(|(surface, _)| surface.clone()) else { return Ok(()) };
        let mut corner = POINT::default();
        let to: ID2D1DeviceContext = surface.BeginDraw(None, &mut corner)?;
        let drawn: Result<()> = (|| {
            to.SetDpi(96.0, 96.0);
            to.SetTransform(&Matrix3x2::translation(corner.x as f32, corner.y as f32));
            to.Clear(Some(&color(0.0, 0.0, 0.0, 1.0)));
            if let (Some(bitmap), Some((sides, place))) = (&bitmap, place) {
                to.DrawBitmap(bitmap, Some(&rect(place)), 1.0, D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR, None, None);
                if let Some(map) = map.as_ref().filter(|_| free) {
                    self.outline(&to, map, sides, place)?;
                }
            }
            self.paint_marks(&to, &marks)?;
            if let Some(at) = self.pointer {
                self.paint_the_pin(&to, on_top, at)?;
            }
            Ok(())
        })();
        surface.EndDraw()?;
        drawn?;
        self.visual.SetContent(&surface)?;
        self.composition.Commit()?;
        let mut state = lock(&self.state);
        state.height = place.map_or(0.0, |(_, place)| place[3] - place[1]);
        state.painted += 1;
        state.took = since.elapsed().as_secs_f32() * 1000.0;
        Ok(())
    }
    /// What the client's free camera sees.
    unsafe fn outline(&self, to: &ID2D1DeviceContext, map: &Map, sides: [f32; 2], place: [f32; 4]) -> Result<()> {
        let Some((from, scale)) = map.apart else { return Ok(()) };
        let corners: Vec<D2D_POINT_2F> = crate::engine_camera::footprint(&self.shared.talk.cameras())
            .into_iter()
            .map(|at| crate::engine_map::pixel(map, at))
            .map(|at| D2D_POINT_2F {
                x: place[0] + (at[0] - from[0]) * scale / sides[0] * (place[2] - place[0]),
                y: place[1] + (at[1] - from[1]) * scale / sides[1] * (place[3] - place[1]),
            })
            .collect();
        if corners.len() < 3 {
            return Ok(());
        }
        let shape = to.GetFactory()?.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(corners[0], D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddLines(&corners[1..]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        to.PushAxisAlignedClip(&rect(place), D2D1_ANTIALIAS_MODE_ALIASED);
        for (paint, wide) in [(color(0.0, 0.0, 0.0, 0.5), 3.0), (color(1.0, 1.0, 1.0, 1.0), 1.3)] {
            to.DrawGeometry(&shape, &to.CreateSolidColorBrush(&paint, None)?, wide, None);
        }
        to.PopAxisAlignedClip();
        Ok(())
    }
    unsafe fn take_faces(&mut self, faces: &[Option<Arc<Vec<u8>>>; 11]) -> Result<()> {
        const SIDE: u32 = hots_play::play::ar::FACE as u32;
        for (own, face) in self.faces.iter_mut().zip(faces) {
            let Some(face) = face.as_ref().filter(|face| face.len() == (SIDE * SIDE * 4) as usize) else {
                *own = None;
                continue;
            };
            if own.as_ref().is_some_and(|own| Arc::ptr_eq(&own.0, face)) {
                continue;
            }
            let how = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R8G8B8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: ManuallyDrop::new(None),
            };
            let bitmap = self.painter.CreateBitmap(D2D_SIZE_U { width: SIDE, height: SIDE }, Some(face.as_ptr().cast()), SIDE * 4, &how)?;
            *own = Some((face.clone(), bitmap));
        }
        Ok(())
    }
    /// What the map tells besides the engine's picture.
    unsafe fn paint_marks(&mut self, to: &ID2D1DeviceContext, marks: &[Mark]) -> Result<()> {
        let of = |color: egui::Color32| {
            let [r, g, b, a] = color.to_srgba_unmultiplied().map(|part| f32::from(part) / 255.0);
            self::color(r, g, b, a)
        };
        let brush = to.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;
        let point = |at: [f32; 2]| D2D_POINT_2F { x: at[0], y: at[1] };
        let circle = |at: [f32; 2], radius: f32| D2D1_ELLIPSE { point: point(at), radiusX: radius, radiusY: radius };
        let factory = to.GetFactory()?;
        let round = factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0 },
            None,
        )?;
        for mark in marks {
            match mark {
                Mark::Line { points, color, width } if points.len() > 1 => {
                    brush.SetColor(&of(*color));
                    if let [a, b] = points[..] {
                        to.DrawLine(point(a), point(b), &brush, *width, &round);
                        continue;
                    }
                    let shape = factory.CreatePathGeometry()?;
                    let sink = shape.Open()?;
                    sink.BeginFigure(point(points[0]), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLines(&points[1..].iter().map(|at| point(*at)).collect::<Vec<_>>());
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    to.DrawGeometry(&shape, &brush, *width, &round);
                }
                Mark::Line { .. } => {}
                Mark::Disc { at, radius, color } => {
                    brush.SetColor(&of(*color));
                    to.FillEllipse(&circle(*at, *radius), &brush);
                }
                Mark::Block { place, round, color } => {
                    brush.SetColor(&of(*color));
                    to.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(*place), radiusX: *round, radiusY: *round }, &brush);
                }
                Mark::Word { at, align, text, size, bold, color, plate } => {
                    let format = self.format(*size, *bold)?;
                    format.SetTextAlignment(if align[0] == 0.5 { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING })?;
                    let letters: Vec<u16> = text.encode_utf16().collect();
                    // laid out in a room that is wide enough, then the room is as wide as the word
                    let layout = self.writer.CreateTextLayout(&letters, &format, 4000.0, 1000.0)?;
                    let mut measured = DWRITE_TEXT_METRICS::default();
                    layout.GetMetrics(&mut measured)?;
                    let (wide, high) = (measured.widthIncludingTrailingWhitespace.ceil(), measured.height);
                    layout.SetMaxWidth(wide)?;
                    let from = [at[0] - wide * align[0], at[1] - high * align[1]];
                    if *plate {
                        brush.SetColor(&of(map_facts::PLATE));
                        let edge = size * 0.42;
                        to.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect([from[0] - edge, from[1] - 1.0, from[0] + wide + edge, from[1] + high + 1.0]), radiusX: edge * 0.8, radiusY: edge * 0.8 }, &brush);
                    }
                    brush.SetColor(&of(*color));
                    to.DrawTextLayout(point(from), &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
                Mark::Face { at, radius, player, dim } => {
                    brush.SetColor(&color(0.04, 0.05, 0.07, 1.0));
                    to.FillEllipse(&circle(*at, *radius), &brush);
                    if let Some((_, face)) = self.faces.get(usize::from(*player)).and_then(|face| face.as_ref()) {
                        // the picture itself paints the circle
                        let paint = to.CreateBitmapBrush(face, None, None)?;
                        let part = radius * 2.0 / hots_play::play::ar::FACE as f32;
                        paint.SetTransform(&Matrix3x2 { M11: part, M12: 0.0, M21: 0.0, M22: part, M31: at[0] - radius, M32: at[1] - radius });
                        paint.SetOpacity(if *dim { 0.35 } else { 1.0 });
                        to.FillEllipse(&circle(*at, *radius), &paint);
                    }
                    brush.SetColor(&of(map_facts::side(*player)));
                    to.DrawEllipse(&circle(*at, *radius), &brush, (radius * 0.13).max(1.0), None);
                }
            }
        }
        Ok(())
    }
    unsafe fn format(&mut self, size: f32, bold: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 4.0).round().max(4.0) as u32, bold);
        if let Some(format) = self.formats.get(&key) {
            return Ok(format.clone());
        }
        if self.formats.len() > 200 {
            self.formats.clear(); // the window was drawn to many sizes
        }
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let made = self.writer.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, key.0 as f32 / 4.0, w!(""))?;
        made.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        self.formats.insert(key, made.clone());
        Ok(made)
    }
    /// The pin shows while the pointer is in the window.
    unsafe fn paint_the_pin(&self, to: &ID2D1DeviceContext, on: bool, pointer: [f32; 2]) -> Result<()> {
        let place = self.pin();
        let over = within(place, pointer);
        let brush = |color| to.CreateSolidColorBrush(&color, None);
        let round = |place: [f32; 4]| D2D1_ROUNDED_RECT { rect: rect(place), radiusX: 6.0, radiusY: 6.0 };
        to.FillRoundedRectangle(&round(place), &brush(if on { color(0.16, 0.42, 0.85, 0.95) } else { color(0.0, 0.0, 0.0, if over { 0.85 } else { 0.6 }) })?);
        let white = brush(color(1.0, 1.0, 1.0, 1.0))?;
        to.DrawText(&[if on { 0xe77a } else { 0xe718 }], &self.icons, &rect(place), &white, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        if over {
            let wide = (place[2] - place[0]) / PIN * 172.0;
            let label = [place[0] - 8.0 - wide, place[1], place[0] - 8.0, place[3]];
            to.FillRoundedRectangle(&round(label), &brush(color(0.0, 0.0, 0.0, 0.85))?);
            let text: Vec<u16> = "Поверх других окон".encode_utf16().collect();
            to.DrawText(&text, &self.words, &rect([label[0], label[1], label[2] - 12.0, label[3]]), &white, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }

    /// The place of the world under a pixel of the window.
    fn world(&self, at: [f32; 2]) -> Option<[f32; 2]> {
        let (sides, place) = self.place()?;
        there(&self.shared.talk.layout().map?, sides, place, at)
    }
    fn go(&self, at: [f32; 2], camera: bool, pressed: bool, queued: bool) {
        if let Some(to) = self.world(at) {
            lock(&self.state).went.push(Go { to, camera, pressed, queued });
            self.context.request_repaint_after_for(ONCE, egui::ViewportId::ROOT);
        }
    }
    fn stands(&self) {
        unsafe {
            let mut outer = RECT::default();
            if !IsIconic(self.window).as_bool() && !IsZoomed(self.window).as_bool() && GetWindowRect(self.window, &mut outer).is_ok() {
                let mut state = lock(&self.state);
                (state.at, state.size) = (Some([outer.left as f32, outer.top as f32]), Some(self.inside()));
            }
        }
    }
    fn put_on_top(&self) {
        let first = if lock(&self.state).on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let _ = unsafe { SetWindowPos(self.window, first, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    /// None: Windows does with this message what it always does.
    unsafe fn message(&mut self, message: u32, w: WPARAM, l: LPARAM) -> Result<Option<LRESULT>> {
        let at = || [(l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32];
        let (left, shift) = (w.0 & 1 != 0, w.0 & 4 != 0); // MK_LBUTTON, MK_SHIFT
        match message {
            PICTURE => {
                TOLD.store(false, Ordering::Release);
                if self.next() {
                    self.paint()?;
                }
            }
            TOP => {
                self.put_on_top();
                self.paint()?;
            }
            WM_SIZE => {
                self.stands();
                self.paint()?;
            }
            WM_MOVE => self.stands(),
            WM_MOUSEMOVE => {
                let at = at();
                if self.pointer.is_none() {
                    let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut leave);
                }
                self.held &= left;
                let pin = self.pin();
                let anew = self.pointer.is_none_or(|before| within(pin, before) != within(pin, at));
                self.pointer = Some(at);
                lock(&self.state).under = self.world(at);
                if self.held {
                    self.go(at, true, false, shift);
                }
                if anew {
                    self.paint()?;
                }
            }
            WM_MOUSELEAVE => {
                self.pointer = None;
                lock(&self.state).under = None;
                self.paint()?;
            }
            // the second press of a double click is a press too
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if within(self.pin(), at()) {
                    lock(&self.state).on_top ^= true;
                    self.put_on_top();
                    self.paint()?;
                } else {
                    self.held = true;
                    SetCapture(self.window);
                    self.go(at(), true, true, shift);
                }
            }
            WM_LBUTTONUP => {
                self.held = false;
                let _ = ReleaseCapture();
            }
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => self.go(at(), false, true, shift),
            // a press on the map leaves the keys with the client; one on the frame gives them back after the moving
            WM_MOUSEACTIVATE => {
                if (l.0 & 0xffff) as u32 == HTCLIENT {
                    return Ok(Some(LRESULT(MA_NOACTIVATE as isize)));
                }
                self.before = GetForegroundWindow();
                return Ok(None);
            }
            WM_EXITSIZEMOVE => {
                self.stands();
                if self.before == self.main && !self.main.is_invalid() {
                    let _ = SetForegroundWindow(self.main);
                }
            }
            WM_ERASEBKGND => return Ok(Some(LRESULT(1))),
            _ => return Ok(None),
        }
        Ok(Some(LRESULT(0)))
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        self.let_go();
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}
fn rect([left, top, right, bottom]: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}
fn within([left, top, right, bottom]: [f32; 4], at: [f32; 2]) -> bool {
    (left..right).contains(&at[0]) && (top..bottom).contains(&at[1])
}

unsafe extern "system" fn told(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_GETMINMAXINFO => {
            let limits = &mut *(l.0 as *mut MINMAXINFO);
            limits.ptMinTrackSize = POINT { x: SMALLEST, y: SMALLEST };
            return LRESULT(0);
        }
        // another screen, with another scale
        WM_DPICHANGED => {
            let to = &*(l.0 as *const RECT);
            let _ = SetWindowPos(window, None, to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return LRESULT(0);
        }
        WM_CLOSE => {
            OWN.with(|own| {
                if let Some(own) = own.try_borrow().ok().as_ref().and_then(|own| own.as_ref()) {
                    lock(&own.state).closed = true;
                    own.context.request_repaint_after_for(ONCE, egui::ViewportId::ROOT);
                }
            });
            let _ = DestroyWindow(window);
            return LRESULT(0);
        }
        LEAVE => {
            let _ = DestroyWindow(window);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    // Windows sends some messages while another one is being worked on: those are its own then
    let done = OWN.with(|own| {
        let mut own = own.try_borrow_mut().ok()?;
        let own = own.as_mut()?;
        match own.message(message, w, l) {
            Ok(done) => done,
            Err(error) => {
                lock(&own.state).error = Some(error.to_string());
                own.context.request_repaint_after_for(ONCE, egui::ViewportId::ROOT);
                Some(LRESULT(0))
            }
        }
    });
    done.unwrap_or_else(|| DefWindowProcW(window, message, w, l))
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
