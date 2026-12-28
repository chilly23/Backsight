//! The way in from Kotlin. See Core.kt for what each function is for.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use egui::{Event, FontFamily, Modifiers, PointerButton, Pos2, pos2};
use jni::errors::{Result, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JFloatArray, JIntArray, JObject};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned};

use crate::state::App;
use crate::ui::{Gui, Screen, Stage};

/// Lives as long as the process, whatever happens to the window.
struct World {
    app: App,
    gui: Gui,
}

/// Kept apart from the world, so that touches never wait for a frame.
struct Input {
    screen: Screen,
    events: Vec<Event>,
    finger: Option<Pos2>,
    typed: Option<(String, usize, usize)>,
}

static WORLD: Mutex<Option<World>> = Mutex::new(None);
static INPUT: Mutex<Input> = Mutex::new(Input {
    screen: Screen {
        width: 1.0,
        height: 1.0,
        density: 1.0,
        scales: [1.0; 5],
        bars: [0.0; 4],
        keyboard: 0.0,
        dark: false,
        still: false,
    },
    events: Vec::new(),
    finger: None,
    typed: None,
});

struct Canvas {
    stage: Stage,
    painter: egui_glow::Painter,
    since: Instant,
}

thread_local! {
    /// Belongs to the drawing thread, like the graphics context it uses.
    static CANVAS: RefCell<Option<Canvas>> = const { RefCell::new(None) };
}

const WAITING: jlong = 1 << 40;

fn input() -> MutexGuard<'static, Input> {
    INPUT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn world<R: Default>(act: impl FnOnce(&mut World) -> R) -> R {
    let mut world = WORLD.lock().unwrap_or_else(PoisonError::into_inner);
    world.as_mut().map(act).unwrap_or_default()
}

/// Runs a call from Kotlin. A panic or an error becomes a Java exception.
fn enter<'l, R: Default>(mut env: EnvUnowned<'l>, act: impl FnOnce(&mut Env<'l>) -> Result<R>) -> R {
    env.with_env(act).resolve::<ThrowRuntimeExAndDefault>()
}

fn optional<'l>(env: &mut Env<'l>, bytes: Option<Vec<u8>>) -> Result<JObject<'l>> {
    match bytes {
        Some(b) => Ok(env.byte_array_from_slice(&b)?.into()),
        None => Ok(JObject::null()),
    }
}

fn wall_clock() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap_or_default().as_millis() as i64
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_begin<'l>(env: EnvUnowned<'l>, _: JObject<'l>, hello: JByteArray<'l>) {
    enter(env, |env| {
        let hello = serde_json::from_slice(&env.convert_byte_array(&hello)?).unwrap_or_default();
        let mut app = App::new(wall_clock);
        app.begin(hello);
        *WORLD.lock().unwrap_or_else(PoisonError::into_inner) = Some(World { app, gui: Gui::default() });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_event<'l>(env: EnvUnowned<'l>, _: JObject<'l>, json: JByteArray<'l>) {
    enter(env, |env| {
        if let Ok(event) = serde_json::from_slice(&env.convert_byte_array(&json)?) {
            world(|w| w.app.on_event(event));
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_reply<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    id: jint,
    ok: jboolean,
    body: JByteArray<'l>,
) {
    enter(env, |env| {
        let body = if body.is_null() { None } else { Some(env.convert_byte_array(&body)?) };
        world(|w| w.app.on_reply(id as u32, ok, body));
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_tick<'l>(env: EnvUnowned<'l>, _: JObject<'l>, at: jlong) {
    enter(env, |_| {
        world(|w| {
            w.app.lock_if_away(at);
            w.app.tick();
        });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_visible<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    on: jboolean,
    at: jlong,
) {
    enter(env, |_| {
        world(|w| if on { w.app.shown(at) } else { w.app.hidden(at) });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_back<'l>(env: EnvUnowned<'l>, _: JObject<'l>) -> jboolean {
    enter(env, |_| Ok(world(|w| w.gui.back(&mut w.app))))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_commands<'l>(env: EnvUnowned<'l>, _: JObject<'l>) -> JObject<'l> {
    enter(env, |env| {
        let commands = world(|w| w.app.take_commands());
        let bytes = (!commands.is_empty()).then(|| serde_json::to_vec(&commands).unwrap_or_default());
        optional(env, bytes)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_blob<'l>(env: EnvUnowned<'l>, _: JObject<'l>, id: jint) -> JObject<'l> {
    enter(env, |env| {
        let bytes = world(|w| w.app.take_blob(id as u32));
        optional(env, bytes)
    })
}

#[unsafe(no_mangle)]
#[expect(clippy::too_many_arguments)]
pub extern "system" fn Java_app_backsight_mobile_Core_screen<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    density: jfloat,
    scales: JFloatArray<'l>,
    bars: JIntArray<'l>,
    keyboard: jint,
    dark: jboolean,
    still: jboolean,
) {
    enter(env, |env| {
        let mut s = [1.0; 5];
        scales.get_region(env, 0, &mut s)?;
        let mut b = [0; 4];
        bars.get_region(env, 0, &mut b)?;
        let screen = &mut input().screen;
        screen.density = density.max(0.5);
        screen.scales = s;
        screen.bars = b.map(|v| v as f32 / screen.density);
        screen.keyboard = keyboard as f32 / screen.density;
        screen.dark = dark;
        screen.still = still;
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_touch<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    phase: jint,
    x: jfloat,
    y: jfloat,
) {
    enter(env, |_| {
        let input = &mut *input();
        let pos = pos2(x, y) / input.screen.density;
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        match (phase, input.finger) {
            (0, _) => {
                input.events.extend([Event::PointerMoved(pos), button(pos, true)]);
                input.finger = Some(pos);
            }
            (1, Some(_)) => {
                // Only the latest position matters to a frame.
                if let Some(Event::PointerMoved(last)) = input.events.last_mut() {
                    *last = pos;
                } else {
                    input.events.push(Event::PointerMoved(pos));
                }
                input.finger = Some(pos);
            }
            (2, Some(_)) => {
                input.events.extend([button(pos, false), Event::PointerGone]);
                input.finger = None;
            }
            // Let go far outside, so that it does not count as a tap.
            (3, Some(_)) => {
                let away = pos2(-1e4, -1e4);
                input.events.extend([Event::PointerMoved(away), button(away, false), Event::PointerGone]);
                input.finger = None;
            }
            _ => {}
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_typed<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    text: JByteArray<'l>,
    start: jint,
    end: jint,
) {
    enter(env, |env| {
        let text = String::from_utf8_lossy(&env.convert_byte_array(&text)?).into_owned();
        input().typed = Some((text, start.max(0) as usize, end.max(0) as usize));
        Ok(())
    });
}

#[link(name = "EGL")]
#[link(name = "GLESv3")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

fn gl_function(name: &str) -> *const c_void {
    let Ok(name) = CString::new(name) else { return std::ptr::null() };
    // SAFETY: the name is a valid C string, and both only look it up.
    unsafe {
        let found = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        if found.is_null() { eglGetProcAddress(name.as_ptr()) } else { found }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_surface<'l>(env: EnvUnowned<'l>, _: JObject<'l>) {
    enter(env, |_| {
        // SAFETY: called by GLSurfaceView with a current context.
        let gl = Arc::new(unsafe { glow::Context::from_loader_function(gl_function) });
        let painter = egui_glow::Painter::new(gl, "", None, false).expect("OpenGL ES 3");
        let stage = Stage::new();
        stage.ctx.add_font_provider(Arc::new(system_font));
        let canvas = Canvas { stage, painter, since: Instant::now() };
        CANVAS.with_borrow_mut(|c| {
            // What the old one held went away with its context.
            if let Some(old) = c.replace(canvas) {
                std::mem::forget(old.painter);
            }
        });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_backsight_mobile_Core_frame<'l>(
    env: EnvUnowned<'l>,
    _: JObject<'l>,
    width: jint,
    height: jint,
) -> jlong {
    enter(env, |_| Ok(CANVAS.with_borrow_mut(|c| c.as_mut().map_or(-1, |c| draw(c, width, height)))))
}

fn draw(canvas: &mut Canvas, width: jint, height: jint) -> jlong {
    let (mut screen, events, typed) = {
        let mut i = input();
        (i.screen.clone(), std::mem::take(&mut i.events), i.typed.take())
    };
    screen.width = width as f32 / screen.density;
    screen.height = height as f32 / screen.density;
    let time = canvas.since.elapsed().as_secs_f64();
    let stage = &canvas.stage;
    let drawn = world(|w| {
        if let Some((text, start, end)) = typed {
            w.gui.typed(text, start, end);
        }
        let output = stage.frame(&mut w.gui, &mut w.app, &screen, events, time);
        Some((output, w.app.has_commands()))
    });
    let Some((mut output, waiting)) = drawn else { return -1 };

    let size = [width as u32, height as u32];
    let shapes = canvas.stage.ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
    canvas.painter.clear(size, [0.0, 0.0, 0.0, 1.0]);
    canvas.painter.paint_and_update_textures(size, output.pixels_per_point, &shapes, &mut output.textures_delta);

    let rest = match Stage::rest(&output) {
        d if d > Duration::from_secs(3600) => -1,
        d => d.as_millis() as jlong,
    };
    rest + if waiting { WAITING } else { 0 }
}

/// The app's own font covers Latin. Names of devices, networks and people can
/// be in any script, for which the phone has fonts.
fn system_font(wanted: &egui::epaint::text::FallbackRequest<'_>) -> Option<egui::epaint::text::FontInsert> {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    use skrifa::MetadataProvider;

    let first = wanted.cluster.chars().next()?;
    let mut files: Vec<_> = std::fs::read_dir("/system/fonts")
        .ok()?
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // Emoji there are pictures, which cannot be drawn as outlines.
            !name.contains("Emoji") && [".ttf", ".otf", ".ttc"].iter().any(|e| name.ends_with(e))
        })
        .collect();
    // Plain weights of the Noto family first; they look closest.
    files.sort_by_key(|p| {
        let name = p.to_string_lossy();
        let odd = ["Bold", "Italic", "Light", "Thin", "Black", "Serif", "Mono"].iter().any(|o| name.contains(o));
        (odd, !name.contains("NotoSans"), name.into_owned())
    });
    files.into_iter().find_map(|path| {
        // SAFETY: the system partition is read-only while the phone runs.
        let map = unsafe { memmap2::Mmap::map(&std::fs::File::open(&path).ok()?).ok()? };
        let font = skrifa::FontRef::from_index(&map, 0).ok()?;
        font.charmap().map(first)?;
        let data = egui::FontData::from_blob(Arc::new(map), 0);
        let family = InsertFontFamily { family: FontFamily::Proportional, priority: FontPriority::Lowest };
        Some(FontInsert::new(&path.to_string_lossy(), data, vec![family]))
    })
}
