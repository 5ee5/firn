//! What differs between desktop and Android: where saves go, whether the
//! player has a touch screen, how dense the screen is, how to leave, and whether
//! motion starts reduced.
//!
//! This is the only file that checks for Android. Everything else asks
//! here, so the rest of the game builds the same way for both.

use std::path::{Path, PathBuf};
use std::{fs, io};

#[cfg_attr(target_os = "android", allow(dead_code))]
const APP_DIR: &str = "firn";
/// What it was called up to 0.1.0, when the program was still `mines`.
#[cfg_attr(target_os = "android", allow(dead_code))]
const OLD_APP_DIR: &str = "mines";

/// The folder for the game's files, or `None` when none can be found.
#[cfg(not(target_os = "android"))]
pub fn data_dir() -> Option<PathBuf> {
    data_dir_from(|key| std::env::var(key).ok())
}

/// The app's internal storage (`Context.getFilesDir()`). It is private to
/// the app, needs no permission and is removed with it.
#[cfg(target_os = "android")]
pub fn data_dir() -> Option<PathBuf> {
    android::files_dir()
}

/// The desktop folder, with the environment lookup passed in so it can be
/// tested.
///
/// - `$XDG_DATA_HOME/firn` when that is an absolute path
/// - otherwise `~/Library/Application Support/firn` on macOS,
///   `%APPDATA%\firn` on Windows, `~/.local/share/firn` elsewhere
#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn data_dir_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_empty = |key: &str| env(key).filter(|v| !v.is_empty());
    let base = if let Some(xdg) = non_empty("XDG_DATA_HOME").filter(|v| Path::new(v).is_absolute())
    {
        PathBuf::from(xdg)
    } else if cfg!(target_os = "windows") {
        PathBuf::from(non_empty("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(non_empty("HOME")?).join("Library/Application Support")
    } else {
        PathBuf::from(non_empty("HOME")?).join(".local/share")
    };
    Some(base.join(APP_DIR))
}

/// Brings the records over from the folder the game used while it was called `mines`, the
/// first time it starts under its new name. Failing isn't fatal: the game starts afresh, and
/// the old folder is still there.
#[cfg(not(target_os = "android"))]
pub fn move_in() {
    if let Some(dir) = data_dir() {
        let _ = adopt(&dir.with_file_name(OLD_APP_DIR), &dir);
    }
}

/// On Android the new name is a new app, which can't read the old one's files.
#[cfg(target_os = "android")]
pub fn move_in() {}

/// Copies the save folder `old` to `new` if there's no `new` yet and `old` holds this game's
/// saves. Returns whether it did. `old` is left as it was.
///
/// The copy is made beside `new` and renamed into place, so a copy cut short never passes for
/// the whole thing: the next start tries again.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn adopt(old: &Path, new: &Path) -> io::Result<bool> {
    // Another program could have a folder called `mines`. Ours has at least one of these.
    let ours = ["save", "progress"].iter().any(|f| old.join(f).is_file());
    if new.exists() || !ours {
        return Ok(false);
    }
    let half = new.with_file_name(format!("{APP_DIR}.new"));
    let _ = fs::remove_dir_all(&half);
    fs::create_dir_all(&half)?;
    for entry in fs::read_dir(old)? {
        let entry = entry?;
        // The saves are plain files, all in one folder.
        if entry.path().is_file() {
            fs::copy(entry.path(), half.join(entry.file_name()))?;
        }
    }
    fs::rename(&half, new)?;
    Ok(true)
}

/// Whether the game is played with a finger: touches are read, a long press flags, and the
/// Sweep / Mark switch and on-screen buttons are shown. Desktop plays with the mouse, even on
/// a touch screen; `FIRN_TOUCH=1` there makes the mouse stand in for a finger, to try the
/// touch controls without a phone.
pub fn is_touch_device() -> bool {
    cfg!(target_os = "android") || std::env::var_os("FIRN_TOUCH").is_some_and(|v| v != "0")
}

/// Whether the finger is really the mouse (`FIRN_TOUCH` on a desktop).
pub fn touch_is_pretended() -> bool {
    is_touch_device() && !cfg!(target_os = "android")
}

/// How many of macroquad's touch pixels make one density-independent
/// pixel (Android's dp, about 1/160 inch), so gestures feel the same size
/// on every screen.
///
/// On Android miniquad reports physical pixels, so this is the display
/// density. On desktop macroquad already divides by the DPI scale, so it's 1, unless
/// `FIRN_TOUCH` gives a density to pretend to (`FIRN_TOUCH=2.75` with
/// `FIRN_WINDOW=1080x2400` is a phone's screen, pixel for pixel).
#[cfg(not(target_os = "android"))]
pub fn touch_px_per_dp() -> f32 {
    static DENSITY: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *DENSITY.get_or_init(|| density_from(std::env::var("FIRN_TOUCH").ok().as_deref()))
}

/// The density `FIRN_TOUCH` asks for: its value if that's a sensible one, else 1.
#[cfg(any(not(target_os = "android"), test))]
fn density_from(touch: Option<&str>) -> f32 {
    touch
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|d| (1.0..=5.0).contains(d))
        .unwrap_or(1.0)
}

/// Read once and kept, since the layout asks every frame.
#[cfg(target_os = "android")]
pub fn touch_px_per_dp() -> f32 {
    static DENSITY: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *DENSITY.get_or_init(|| android::density().filter(|d| *d > 0.0).unwrap_or(1.0))
}

/// Leave from the title screen. Desktop quits; returns true when the caller should end
/// the main loop.
#[cfg(not(target_os = "android"))]
pub fn leave() -> bool {
    true
}

/// On Android the app goes to the background instead, as Android 12+ does for back on
/// a launcher's activity. Ending the loop wouldn't finish the activity: it would sit
/// there black until the system killed it.
#[cfg(target_os = "android")]
pub fn leave() -> bool {
    android::move_to_back();
    false
}

/// Samples a pixel to ask the window for, so slanted edges come out smooth.
#[cfg(not(target_os = "android"))]
pub fn sample_count() -> i32 {
    4
}

/// On Android only if the GPU has such a framebuffer: miniquad stops dead when it's refused,
/// and software renderers (the emulator's, for one) have none. Rough edges beat no game.
#[cfg(target_os = "android")]
pub fn sample_count() -> i32 {
    if android::multisampled(4) {
        4
    } else {
        1
    }
}

/// A short buzz. Desktop has nothing to buzz.
#[cfg(not(target_os = "android"))]
pub fn vibrate(_: crate::haptics::Buzz) {}

#[cfg(target_os = "android")]
pub fn vibrate(b: crate::haptics::Buzz) {
    use crate::haptics::Buzz;
    // `VibrationEffect`'s predefined effects (API 29+), and a one-shot length in ms for
    // older phones.
    let (effect, ms) = match b {
        Buzz::Tick => (2, 12),   // EFFECT_TICK
        Buzz::Click => (5, 30),  // EFFECT_HEAVY_CLICK
        Buzz::Double => (1, 60), // EFFECT_DOUBLE_CLICK
    };
    android::vibrate(effect, ms);
}

/// Puts `text` where other apps can paste it from. Returns whether that worked, as far as
/// anyone can tell.
#[cfg(not(target_os = "android"))]
pub fn copy(text: &str) -> bool {
    macroquad::miniquad::window::clipboard_set(text);
    true
}

/// What another app copied, if it's text.
#[cfg(not(target_os = "android"))]
pub fn paste() -> Option<String> {
    macroquad::miniquad::window::clipboard_get()
}

// miniquad has no clipboard on Android.
#[cfg(target_os = "android")]
pub fn copy(text: &str) -> bool {
    android::copy(text)
}

#[cfg(target_os = "android")]
pub fn paste() -> Option<String> {
    android::paste()
}

/// The old app's files called `names`, each with what's in it, as far as it's there and hands
/// them over. On a desktop [`move_in`] has seen to them.
#[cfg(not(target_os = "android"))]
pub fn old_records(_names: Vec<String>) -> Vec<(String, String)> {
    Vec::new()
}

#[cfg(target_os = "android")]
pub fn old_records(names: Vec<String>) -> Vec<(String, String)> {
    android::old_records(names).unwrap_or_default()
}

/// Whether the old app's records are on the clipboard. Only a phone has an old app; with
/// `FIRN_TOUCH` a desktop pretends to.
#[cfg(not(target_os = "android"))]
pub fn records_waiting() -> bool {
    touch_is_pretended() && paste().is_some_and(|t| crate::records::are_in(&t))
}

/// It goes by the clip's label: reading the clip itself would have Android tell the player
/// so, every time.
#[cfg(target_os = "android")]
pub fn records_waiting() -> bool {
    android::clip_label().as_deref() == Some(crate::records::LABEL)
}

/// What the title's button for a newer version says, and what it opens: here, the page of the
/// newest release.
#[cfg(not(target_os = "android"))]
pub const UPDATES: (&str, &str) = ("Updates", "https://github.com/5ee5/firn/releases/latest");

/// On a phone it's the APK itself, which the browser downloads. GitHub finds the newest release
/// by itself, but only if every release has a file of just this name.
#[cfg(target_os = "android")]
pub const UPDATES: (&str, &str) = (
    "Get newest",
    "https://github.com/5ee5/firn/releases/latest/download/firn.apk",
);

/// Opens `url` in the player's browser. Returns whether there was one to ask.
#[cfg(not(target_os = "android"))]
pub fn open_page(url: &str) -> bool {
    use std::process::{Command, Stdio};
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let asked = Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match asked {
        Ok(mut child) => {
            // Someone has to wait for it when it's done, and it mustn't be the game.
            std::thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "android")]
pub fn open_page(url: &str) -> bool {
    android::open_page(url)
}

/// Reduced motion before the player has chosen. On Android it follows
/// the system's "Remove animations" setting; desktop starts with motion.
#[cfg(not(target_os = "android"))]
pub fn reduced_motion_default() -> bool {
    false
}

#[cfg(target_os = "android")]
pub fn reduced_motion_default() -> bool {
    android::animations_off()
}

/// Calls into the Java activity that miniquad starts, on the game thread, which
/// `attach_jni_env` attaches to the VM. Most run once at startup or when leaving; `vibrate`
/// and the clipboard run during play, so they free their local references as they go.
#[cfg(target_os = "android")]
mod android {
    use std::ffi::{CStr, CString};
    use std::path::PathBuf;

    use macroquad::miniquad::native::android::{attach_jni_env, ndk_sys, ACTIVITY};
    use macroquad::miniquad::{call_object_method, call_void_method, get_utf_str};

    /// Clear a pending Java exception, so a failed call is just `None`.
    unsafe fn threw(env: *mut ndk_sys::JNIEnv) -> bool {
        if (**env).ExceptionCheck.unwrap()(env) != 0 {
            (**env).ExceptionClear.unwrap()(env);
            true
        } else {
            false
        }
    }

    pub fn files_dir() -> Option<PathBuf> {
        // SAFETY: ACTIVITY is the global ref miniquad made at startup, and
        // every object is checked for null before it is used.
        unsafe {
            let env = attach_jni_env();
            let dir = call_object_method!(env, ACTIVITY, "getFilesDir", "()Ljava/io/File;");
            if threw(env) || dir.is_null() {
                return None;
            }
            let path = call_object_method!(env, dir, "getAbsolutePath", "()Ljava/lang/String;");
            if threw(env) || path.is_null() {
                return None;
            }
            Some(PathBuf::from(get_utf_str!(env, path)))
        }
    }

    /// `getResources().getDisplayMetrics().density`.
    pub fn density() -> Option<f32> {
        // SAFETY: as in `files_dir`.
        unsafe {
            let env = attach_jni_env();
            let res = call_object_method!(
                env,
                ACTIVITY,
                "getResources",
                "()Landroid/content/res/Resources;"
            );
            if threw(env) || res.is_null() {
                return None;
            }
            let metrics = call_object_method!(
                env,
                res,
                "getDisplayMetrics",
                "()Landroid/util/DisplayMetrics;"
            );
            if threw(env) || metrics.is_null() {
                return None;
            }
            let class = (**env).GetObjectClass.unwrap()(env, metrics);
            let field = (**env).GetFieldID.unwrap()(env, class, c"density".as_ptr(), c"F".as_ptr());
            if threw(env) || field.is_null() {
                return None;
            }
            Some((**env).GetFloatField.unwrap()(env, metrics, field))
        }
    }

    /// `moveTaskToBack(true)`: the app goes to the background, as the home button does.
    pub fn move_to_back() {
        // SAFETY: as in `files_dir`.
        unsafe {
            let env = attach_jni_env();
            let class = (**env).GetObjectClass.unwrap()(env, ACTIVITY);
            let method = (**env).GetMethodID.unwrap()(
                env,
                class,
                c"moveTaskToBack".as_ptr(),
                c"(Z)Z".as_ptr(),
            );
            if threw(env) || method.is_null() {
                return;
            }
            // A jboolean passes through JNI's C varargs as an int.
            (**env).CallBooleanMethod.unwrap()(env, ACTIVITY, method, 1i32);
            threw(env);
        }
    }

    /// Whether the GPU offers a window framebuffer with `samples` samples a pixel. This asks
    /// EGL what miniquad is about to ask it, with the same list of wants.
    pub fn multisampled(samples: i32) -> bool {
        use macroquad::miniquad::native::egl::{
            EGLConfig, EGLint, LibEgl, EGL_ALPHA_SIZE, EGL_BLUE_SIZE, EGL_DEPTH_SIZE,
            EGL_GREEN_SIZE, EGL_NONE, EGL_RED_SIZE, EGL_SAMPLES, EGL_STENCIL_SIZE,
            EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        };
        use std::ptr::null_mut;
        let Ok(egl) = LibEgl::try_load() else {
            return false;
        };
        #[rustfmt::skip]
        let wants = [
            EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
            EGL_RED_SIZE, 8,
            EGL_GREEN_SIZE, 8,
            EGL_BLUE_SIZE, 8,
            EGL_ALPHA_SIZE, 0,
            EGL_DEPTH_SIZE, 16,
            EGL_STENCIL_SIZE, 0,
            EGL_SAMPLES, samples as u32,
            EGL_NONE,
        ];
        // SAFETY: the display is checked before it's used, and EGL writes at most the 32
        // configs there's room for. The display stays initialised for miniquad, which
        // initialises it again itself.
        unsafe {
            let display = (egl.eglGetDisplay)(null_mut::<std::ffi::c_void>() as _);
            if display.is_null() || (egl.eglInitialize)(display, null_mut(), null_mut()) == 0 {
                return false;
            }
            let mut configs: Vec<EGLConfig> = vec![null_mut(); 32];
            let mut count: EGLint = 0;
            let ok = (egl.eglChooseConfig)(
                display,
                wants.as_ptr() as _,
                configs.as_mut_ptr(),
                32,
                &mut count,
            );
            ok != 0 && count > 0
        }
    }

    /// Does `work` with room for a few local references, all freed after it. A Java exception
    /// on the way is cleared.
    unsafe fn framed<T>(work: impl FnOnce(*mut ndk_sys::JNIEnv) -> Option<T>) -> Option<T> {
        let env = attach_jni_env();
        if (**env).PushLocalFrame.unwrap()(env, 32) != 0 {
            threw(env);
            return None;
        }
        let done = work(env);
        threw(env);
        (**env).PopLocalFrame.unwrap()(env, std::ptr::null_mut());
        done
    }

    /// `getSystemService("clipboard")`: the `ClipboardManager`.
    unsafe fn clipboard(env: *mut ndk_sys::JNIEnv) -> Option<ndk_sys::jobject> {
        let name = (**env).NewStringUTF.unwrap()(env, c"clipboard".as_ptr());
        let manager = call_object_method!(
            env,
            ACTIVITY,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            name
        );
        (!threw(env) && !manager.is_null()).then_some(manager)
    }

    /// `clipboard.setPrimaryClip(ClipData.newPlainText("Firn", text))`.
    pub fn copy(text: &str) -> bool {
        let Ok(text) = CString::new(text) else {
            return false;
        };
        // SAFETY: as in `files_dir`; every reference made here is freed by `framed`.
        let done = unsafe {
            framed(|env| {
                let manager = clipboard(env)?;
                let class = (**env).FindClass.unwrap()(env, c"android/content/ClipData".as_ptr());
                if threw(env) || class.is_null() {
                    return None;
                }
                let make = (**env).GetStaticMethodID.unwrap()(
                    env,
                    class,
                    c"newPlainText".as_ptr(),
                    c"(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                        .as_ptr(),
                );
                if threw(env) || make.is_null() {
                    return None;
                }
                let label = (**env).NewStringUTF.unwrap()(env, c"Firn".as_ptr());
                let text = (**env).NewStringUTF.unwrap()(env, text.as_ptr());
                let clip = (**env).CallStaticObjectMethod.unwrap()(env, class, make, label, text);
                if threw(env) || clip.is_null() {
                    return None;
                }
                call_void_method!(
                    env,
                    manager,
                    "setPrimaryClip",
                    "(Landroid/content/ClipData;)V",
                    clip
                );
                (!threw(env)).then_some(())
            })
        };
        done.is_some()
    }

    /// `clipboard.getPrimaryClipDescription().getLabel().toString()`.
    pub fn clip_label() -> Option<String> {
        // SAFETY: as in `copy`.
        unsafe {
            framed(|env| {
                let manager = clipboard(env)?;
                let about = call_object_method!(
                    env,
                    manager,
                    "getPrimaryClipDescription",
                    "()Landroid/content/ClipDescription;"
                );
                if threw(env) || about.is_null() {
                    return None;
                }
                let label =
                    call_object_method!(env, about, "getLabel", "()Ljava/lang/CharSequence;");
                if threw(env) || label.is_null() {
                    return None;
                }
                let text = call_object_method!(env, label, "toString", "()Ljava/lang/String;");
                if threw(env) || text.is_null() {
                    return None;
                }
                Some(get_utf_str!(env, text).to_string())
            })
        }
    }

    /// `clipboard.getPrimaryClip().getItemAt(0).coerceToText(activity).toString()`.
    pub fn paste() -> Option<String> {
        // SAFETY: as in `copy`.
        unsafe {
            framed(|env| {
                let manager = clipboard(env)?;
                let clip = call_object_method!(
                    env,
                    manager,
                    "getPrimaryClip",
                    "()Landroid/content/ClipData;"
                );
                if threw(env) || clip.is_null() {
                    return None;
                }
                let item = call_object_method!(
                    env,
                    clip,
                    "getItemAt",
                    "(I)Landroid/content/ClipData$Item;",
                    0i32
                );
                if threw(env) || item.is_null() {
                    return None;
                }
                let words = call_object_method!(
                    env,
                    item,
                    "coerceToText",
                    "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                    ACTIVITY
                );
                if threw(env) || words.is_null() {
                    return None;
                }
                let text = call_object_method!(env, words, "toString", "()Ljava/lang/String;");
                if threw(env) || text.is_null() {
                    return None;
                }
                Some(get_utf_str!(env, text).to_string())
            })
        }
    }

    /// `Uri.parse(text)`.
    unsafe fn uri(env: *mut ndk_sys::JNIEnv, text: &CStr) -> Option<ndk_sys::jobject> {
        let class = (**env).FindClass.unwrap()(env, c"android/net/Uri".as_ptr());
        if threw(env) || class.is_null() {
            return None;
        }
        let parse = (**env).GetStaticMethodID.unwrap()(
            env,
            class,
            c"parse".as_ptr(),
            c"(Ljava/lang/String;)Landroid/net/Uri;".as_ptr(),
        );
        if threw(env) || parse.is_null() {
            return None;
        }
        let text = (**env).NewStringUTF.unwrap()(env, text.as_ptr());
        let uri = (**env).CallStaticObjectMethod.unwrap()(env, class, parse, text);
        (!threw(env) && !uri.is_null()).then_some(uri)
    }

    /// `getContentResolver().call(Uri.parse("content://rust.mines.records"), "records", null,
    /// null)`, and from the `Bundle` that comes back `getString(name)` for each of `names`. The
    /// old app's `Records.java` answers. `None` if that app isn't there, or doesn't know how.
    pub fn old_records(names: Vec<String>) -> Option<Vec<(String, String)>> {
        // SAFETY: as in `copy`.
        unsafe {
            framed(|env| {
                let uri = uri(env, c"content://rust.mines.records")?;
                let resolver = call_object_method!(
                    env,
                    ACTIVITY,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;"
                );
                if threw(env) || resolver.is_null() {
                    return None;
                }
                let method = (**env).NewStringUTF.unwrap()(env, c"records".as_ptr());
                let nothing: ndk_sys::jobject = std::ptr::null_mut();
                let bundle = call_object_method!(
                    env,
                    resolver,
                    "call",
                    "(Landroid/net/Uri;Ljava/lang/String;Ljava/lang/String;Landroid/os/Bundle;)Landroid/os/Bundle;",
                    uri,
                    method,
                    nothing,
                    nothing
                );
                // It throws if there's no such app, or if that says no.
                if threw(env) || bundle.is_null() {
                    return None;
                }
                let mut files = Vec::new();
                for name in names {
                    let key = CString::new(name.as_str()).ok()?;
                    let key = (**env).NewStringUTF.unwrap()(env, key.as_ptr());
                    let text = call_object_method!(
                        env,
                        bundle,
                        "getString",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        key
                    );
                    if !threw(env) && !text.is_null() {
                        files.push((name, get_utf_str!(env, text).to_string()));
                    }
                }
                Some(files)
            })
        }
    }

    /// `startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)))`: whichever app opens web
    /// pages. It's that app that goes online, so this one needs no permission to.
    pub fn open_page(url: &str) -> bool {
        let Ok(url) = CString::new(url) else {
            return false;
        };
        // SAFETY: as in `copy`.
        let done = unsafe {
            framed(|env| {
                let uri = uri(env, &url)?;
                let class = (**env).FindClass.unwrap()(env, c"android/content/Intent".as_ptr());
                if threw(env) || class.is_null() {
                    return None;
                }
                let make = (**env).GetMethodID.unwrap()(
                    env,
                    class,
                    c"<init>".as_ptr(),
                    c"(Ljava/lang/String;Landroid/net/Uri;)V".as_ptr(),
                );
                if threw(env) || make.is_null() {
                    return None;
                }
                let view =
                    (**env).NewStringUTF.unwrap()(env, c"android.intent.action.VIEW".as_ptr());
                let intent = (**env).NewObject.unwrap()(env, class, make, view, uri);
                if threw(env) || intent.is_null() {
                    return None;
                }
                call_void_method!(
                    env,
                    ACTIVITY,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                    intent
                );
                // It throws if no app opens web pages.
                (!threw(env)).then_some(())
            })
        };
        done.is_some()
    }

    /// `getSystemService("vibrator").vibrate(effect)`, with `effect` the predefined
    /// `VibrationEffect` `id`, or a one-shot of `ms` where those don't exist (before API
    /// 29). Needs the VIBRATE permission, which the manifest asks for.
    pub fn vibrate(id: i32, ms: i64) {
        // SAFETY: as in `files_dir`. The local frame frees every reference made here,
        // since this thread never returns to Java to free them.
        unsafe {
            let env = attach_jni_env();
            if (**env).PushLocalFrame.unwrap()(env, 16) != 0 {
                threw(env);
                return;
            }
            let name = (**env).NewStringUTF.unwrap()(env, c"vibrator".as_ptr());
            let vibrator = call_object_method!(
                env,
                ACTIVITY,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                name
            );
            let class = (**env).FindClass.unwrap()(env, c"android/os/VibrationEffect".as_ptr());
            if !threw(env) && !vibrator.is_null() && !class.is_null() {
                let static_method = |name: &CStr, sig: &CStr| {
                    let m =
                        (**env).GetStaticMethodID.unwrap()(env, class, name.as_ptr(), sig.as_ptr());
                    if threw(env) {
                        std::ptr::null_mut()
                    } else {
                        m
                    }
                };
                let predefined =
                    static_method(c"createPredefined", c"(I)Landroid/os/VibrationEffect;");
                let effect = if !predefined.is_null() {
                    (**env).CallStaticObjectMethod.unwrap()(env, class, predefined, id)
                } else {
                    let one_shot =
                        static_method(c"createOneShot", c"(JI)Landroid/os/VibrationEffect;");
                    if one_shot.is_null() {
                        std::ptr::null_mut()
                    } else {
                        // DEFAULT_AMPLITUDE
                        (**env).CallStaticObjectMethod.unwrap()(env, class, one_shot, ms, -1i32)
                    }
                };
                if !threw(env) && !effect.is_null() {
                    macroquad::miniquad::call_void_method!(
                        env,
                        vibrator,
                        "vibrate",
                        "(Landroid/os/VibrationEffect;)V",
                        effect
                    );
                    threw(env);
                }
            }
            (**env).PopLocalFrame.unwrap()(env, std::ptr::null_mut());
        }
    }

    /// Whether "Remove animations" is on, which sets the animator
    /// duration scale to 0.
    pub fn animations_off() -> bool {
        // SAFETY: as in `files_dir`.
        unsafe {
            let env = attach_jni_env();
            let resolver = call_object_method!(
                env,
                ACTIVITY,
                "getContentResolver",
                "()Landroid/content/ContentResolver;"
            );
            if threw(env) || resolver.is_null() {
                return false;
            }
            let class =
                (**env).FindClass.unwrap()(env, c"android/provider/Settings$Global".as_ptr());
            if threw(env) || class.is_null() {
                return false;
            }
            let method = (**env).GetStaticMethodID.unwrap()(
                env,
                class,
                c"getFloat".as_ptr(),
                c"(Landroid/content/ContentResolver;Ljava/lang/String;F)F".as_ptr(),
            );
            if threw(env) || method.is_null() {
                return false;
            }
            let name = (**env).NewStringUTF.unwrap()(env, c"animator_duration_scale".as_ptr());
            // A float passes through JNI's C varargs as a double.
            let scale =
                (**env).CallStaticFloatMethod.unwrap()(env, class, method, resolver, name, 1.0f64);
            !threw(env) && scale == 0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firn_touch_may_give_a_density_to_pretend_to() {
        assert_eq!(density_from(None), 1.0);
        assert_eq!(density_from(Some("1")), 1.0);
        assert_eq!(density_from(Some("2.75")), 2.75);
        // Nonsense is no density at all.
        assert_eq!(density_from(Some("yes")), 1.0);
        assert_eq!(density_from(Some("0")), 1.0);
        assert_eq!(density_from(Some("40")), 1.0);
    }

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        }
    }

    /// An empty folder of the test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("firn-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_old_save_folder_is_copied_over_once() {
        let base = scratch("adopt");
        let (old, new) = (base.join("mines"), base.join("firn"));
        // Nothing to bring.
        assert!(!adopt(&old, &new).unwrap() && !new.exists());
        fs::create_dir(&old).unwrap();
        for (name, text) in [
            ("save", "music=0\n"),
            ("progress", "beginner.games=4\nbeginner.wins=3\n"),
            ("replay-beginner", "a replay"),
            ("game", "a game"),
        ] {
            fs::write(old.join(name), text).unwrap();
        }
        // A copy that was cut short last time is started again.
        fs::create_dir(base.join("firn.new")).unwrap();
        fs::write(base.join("firn.new/half"), "").unwrap();
        assert!(adopt(&old, &new).unwrap());
        let mut names: Vec<_> = fs::read_dir(&new)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["game", "progress", "replay-beginner", "save"]);
        assert_eq!(fs::read_to_string(new.join("save")).unwrap(), "music=0\n");
        assert!(!base.join("firn.new").exists());
        // The old folder stays, and what's played since isn't overwritten from it.
        assert!(old.join("progress").is_file());
        fs::write(new.join("save"), "music=1\n").unwrap();
        assert!(!adopt(&old, &new).unwrap());
        assert_eq!(fs::read_to_string(new.join("save")).unwrap(), "music=1\n");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn someone_elses_mines_folder_is_left_alone() {
        let base = scratch("not-ours");
        let (old, new) = (base.join("mines"), base.join("firn"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("scores.db"), "").unwrap();
        assert!(!adopt(&old, &new).unwrap() && !new.exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn xdg_data_home_wins_when_absolute() {
        let dir = data_dir_from(env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/a")]));
        assert_eq!(dir, Some(PathBuf::from("/data/firn")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_relative_or_empty_xdg_falls_back_to_home() {
        for xdg in ["data", ""] {
            let dir = data_dir_from(env(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/a")]));
            assert_eq!(dir, Some(PathBuf::from("/home/a/.local/share/firn")));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_home_means_no_folder() {
        assert_eq!(data_dir_from(env(&[])), None);
    }
}
