use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, MutexGuard, PoisonError,
};

use tauri::{
    async_runtime::spawn_blocking,
    include_image,
    menu::{Menu, MenuEvent, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Wry,
};

use crate::recording::{ActivePhase, ActiveRecording, Recorder};

const TRAY_ID: &str = "recording";

#[derive(Default)]
struct Indicator {
    shown: Mutex<Option<Shown>>,
    failed: AtomicBool,
}

impl Indicator {
    fn shown(&self) -> MutexGuard<'_, Option<Shown>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Each recording gets its own menu items. Tauri gives every item a new ID, so
/// a late click cannot match the next recording.
struct Shown {
    recording: ActiveRecording,
    status: MenuItem<Wry>,
    stop: MenuItem<Wry>,
}

struct Labels {
    status: &'static str,
    stop: &'static str,
    can_stop: bool,
}

fn labels(phase: ActivePhase) -> Labels {
    match phase {
        ActivePhase::Starting => Labels {
            status: "Starting… / Iniciando…",
            stop: "Cancel / Cancelar",
            can_stop: true,
        },
        ActivePhase::Recording => Labels {
            status: "Recording / Grabando",
            stop: "Stop recording / Detener grabación",
            can_stop: true,
        },
        ActivePhase::Stopping => Labels {
            status: "Saving… / Guardando…",
            stop: "Stop recording / Detener grabación",
            can_stop: false,
        },
    }
}

fn tooltip(labels: &Labels) -> String {
    format!("Patient Side Scribe: {}", labels.status)
}

pub fn install(app: &AppHandle) {
    app.manage(Indicator::default());
    app.on_menu_event(on_menu_event);
    let handle = app.clone();
    let watching = app.state::<Recorder>().watch_latest(move |active| {
        let app = handle.clone();
        // Fails only once the app is exiting.
        let _ = handle.run_on_main_thread(move || show(&app, active));
    });
    if watching.is_err() {
        app.state::<Indicator>()
            .failed
            .store(true, Ordering::Relaxed);
    }
}

pub fn has_failed(app: &AppHandle) -> bool {
    app.state::<Indicator>().failed.load(Ordering::Relaxed)
}

pub fn remove(app: &AppHandle) {
    app.state::<Indicator>().shown().take();
    if let Some(tray) = app.remove_tray_by_id(TRAY_ID) {
        // An open menu can keep the tray alive, but it must not stay visible.
        let _ = tray.set_visible(false);
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let recording = app
        .state::<Indicator>()
        .shown()
        .as_ref()
        .filter(|shown| event.id() == shown.stop.id())
        .map(|shown| shown.recording.clone());
    if let Some(recording) = recording {
        spawn_blocking(move || recording.stop());
    }
}

fn show(app: &AppHandle, active: Option<ActiveRecording>) {
    let updated = match active {
        Some(recording) => update(app, recording),
        None => {
            remove(app);
            Ok(())
        }
    };
    if updated.is_err() {
        remove(app);
    }
    app.state::<Indicator>()
        .failed
        .store(updated.is_err(), Ordering::Relaxed);
}

fn update(app: &AppHandle, recording: ActiveRecording) -> tauri::Result<()> {
    let labels = labels(recording.phase());
    let indicator = app.state::<Indicator>();
    if let Some(shown) = &*indicator.shown() {
        if shown.recording.is_same_recording(&recording) {
            shown.status.set_text(labels.status)?;
            shown.stop.set_text(labels.stop)?;
            if let Some(tray) = app.tray_by_id(TRAY_ID) {
                tray.set_tooltip(Some(tooltip(&labels)))?;
            }
            return shown.stop.set_enabled(labels.can_stop);
        }
    }

    remove(app);
    let status = MenuItem::new(app, labels.status, false, None::<&str>)?;
    let stop = MenuItem::new(app, labels.stop, labels.can_stop, None::<&str>)?;
    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(include_image!("./icons/recording.png"))
        .tooltip(tooltip(&labels))
        .menu(&Menu::with_items(app, &[&status, &stop])?)
        .build(app)?;
    #[cfg(target_os = "macos")]
    accessibility::open_menu_when_pressed(app, &_tray)?;
    *indicator.shown() = Some(Shown {
        recording,
        status,
        stop,
    });
    Ok(())
}

/// Tauri opens the menu only for mouse clicks. VoiceOver and the keyboard press
/// the button instead, which does nothing unless the button has an action.
#[cfg(target_os = "macos")]
mod accessibility {
    use std::cell::OnceCell;

    use objc2::{
        define_class, msg_send,
        rc::Retained,
        runtime::{AnyObject, NSObject},
        sel, AnyThread, DefinedClass, MainThreadMarker,
    };
    use tauri::{tray::TrayIcon, AppHandle};

    use super::TRAY_ID;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this has no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "PatientSideScribeMenuOpener"]
        #[ivars = AppHandle]
        struct MenuOpener;

        impl MenuOpener {
            #[unsafe(method(openMenu:))]
            fn open_menu(&self, _sender: Option<&AnyObject>) {
                if let Some(tray) = self.ivars().tray_by_id(TRAY_ID) {
                    let _ = tray.show_menu();
                }
            }
        }
    );

    impl MenuOpener {
        fn new(app: AppHandle) -> Retained<Self> {
            let this = Self::alloc().set_ivars(app);
            // SAFETY: `init` is NSObject's initializer and takes no arguments.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// Buttons do not keep their target alive.
        static OPENER: OnceCell<Retained<MenuOpener>> = const { OnceCell::new() };
    }

    pub fn open_menu_when_pressed(app: &AppHandle, tray: &TrayIcon) -> tauri::Result<()> {
        let app = app.clone();
        tray.with_inner_tray_icon(move |tray| {
            let button = MainThreadMarker::new()
                .and_then(|main_thread| tray.ns_status_item()?.button(main_thread));
            let Some(button) = button else { return };
            OPENER.with(|opener| {
                let opener = opener.get_or_init(|| MenuOpener::new(app));
                // SAFETY: The target lives as long as the main thread, and its
                // action takes the one argument that AppKit passes.
                unsafe {
                    button.setTarget(Some(opener));
                    button.setAction(Some(sel!(openMenu:)));
                }
            });
        })
    }
}
