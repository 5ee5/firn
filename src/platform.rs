//! What differs between desktop and Android: where saves go, whether the
//! player has a touch screen, how dense the screen is, how to leave, and whether
//! motion starts reduced.
//!
//! This is the only file that checks for Android. Everything else asks
//! here, so the rest of the game builds the same way for both.

use std::path::{Path, PathBuf};

#[cfg_attr(target_os = "android", allow(dead_code))]
const APP_DIR: &str = "mines";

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
/// - `$XDG_DATA_HOME/mines` when that is an absolute path
/// - otherwise `~/Library/Application Support/mines` on macOS,
///   `%APPDATA%\mines` on Windows, `~/.local/share/mines` elsewhere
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

/// Whether the game is played with a finger: touches are read, a long press flags, and the
/// Sweep / Mark switch and on-screen buttons are shown. Desktop plays with the mouse, even on
/// a touch screen; `MINES_TOUCH=1` there makes the mouse stand in for a finger, to try the
/// touch controls without a phone.
pub fn is_touch_device() -> bool {
    cfg!(target_os = "android") || std::env::var_os("MINES_TOUCH").is_some_and(|v| v != "0")
}

/// Whether the finger is really the mouse (`MINES_TOUCH` on a desktop).
pub fn touch_is_pretended() -> bool {
    is_touch_device() && !cfg!(target_os = "android")
}

/// How many of macroquad's touch pixels make one density-independent
/// pixel (Android's dp, about 1/160 inch), so gestures feel the same size
/// on every screen.
///
/// On Android miniquad reports physical pixels, so this is the display
/// density. On desktop macroquad already divides by the DPI scale, so it's 1, unless
/// `MINES_TOUCH` gives a density to pretend to (`MINES_TOUCH=2.75` with
/// `MINES_WINDOW=1080x2400` is a phone's screen, pixel for pixel).
#[cfg(not(target_os = "android"))]
pub fn touch_px_per_dp() -> f32 {
    static DENSITY: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *DENSITY.get_or_init(|| density_from(std::env::var("MINES_TOUCH").ok().as_deref()))
}

/// The density `MINES_TOUCH` asks for: its value if that's a sensible one, else 1.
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

// miniquad has no clipboard on Android.
#[cfg(target_os = "android")]
pub fn copy(text: &str) -> bool {
    android::copy(text)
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
/// runs during play, so it frees its local references as it goes.
#[cfg(target_os = "android")]
mod android {
    use std::ffi::CString;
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
        if (**env).PushLocalFrame.unwrap()(env, 16) != 0 {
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

    /// `clipboard.setPrimaryClip(ClipData.newPlainText(LABEL, text))`.
    pub fn copy(text: &str) -> bool {
        let texts = (CString::new(crate::records::LABEL), CString::new(text));
        let (Ok(label), Ok(text)) = texts else {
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
                let label = (**env).NewStringUTF.unwrap()(env, label.as_ptr());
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
                let static_method = |name: &std::ffi::CStr, sig: &std::ffi::CStr| {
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
    fn mines_touch_may_give_a_density_to_pretend_to() {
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

    #[test]
    fn xdg_data_home_wins_when_absolute() {
        let dir = data_dir_from(env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/a")]));
        assert_eq!(dir, Some(PathBuf::from("/data/mines")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_relative_or_empty_xdg_falls_back_to_home() {
        for xdg in ["data", ""] {
            let dir = data_dir_from(env(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/a")]));
            assert_eq!(dir, Some(PathBuf::from("/home/a/.local/share/mines")));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_home_means_no_folder() {
        assert_eq!(data_dir_from(env(&[])), None);
    }
}
