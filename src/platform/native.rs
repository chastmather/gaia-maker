use std::{io::Write, path::PathBuf, sync::Arc};

use bevy::{
    prelude::{ContextExt, Entity, Local, MessageReader, Query, Res, ResMut, Result, With},
    time::{Real, Time, Timer},
    window::{PrimaryWindow, WindowResized},
};

use super::WindowConfig;
use crate::saveload::SavedTime;

static DATA_DIR: std::sync::LazyLock<Option<std::path::PathBuf>> =
    std::sync::LazyLock::new(find_data_dir);

pub const SAVE_DIRS_LIMIT: bool = false;

pub fn data_dir() -> Option<&'static std::path::Path> {
    DATA_DIR.as_ref().map(|path| path.as_ref())
}

// #[cfg(feature = "asset_tar")]
// pub fn addon_directory() -> Vec<std::path::PathBuf> {
//     data_dir()
//         .map(|data_dir| data_dir.join("addons"))
//         .into_iter()
//         .collect()
// }

#[cfg(test)]
fn find_data_dir() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(test))]
fn find_data_dir() -> Option<std::path::PathBuf> {
    dirs::data_dir().map(|path| path.join(env!("CARGO_PKG_NAME")))
}

/// Read file under the data directory
pub fn read_data_file(file_name: &str) -> Result<String> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    std::fs::read_to_string(data_dir.join(file_name)).with_context(|| format!("read {file_name}"))
}

/// Write string data to a file under the data directory
pub fn write_data_file(file_name: &str, content: &str) -> Result<()> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(data_dir.join(file_name), content)?;
    Ok(())
}

pub fn write_savefile(dir_name: &str, file_name: &str, data: &[u8]) -> Result<()> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    let save_dir_path = data_dir.join("saves").join(dir_name);
    std::fs::create_dir_all(&save_dir_path)?;
    let file_path = save_dir_path.join(file_name);

    let mut w = zstd::stream::write::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(file_path)?),
        3,
    )?;
    w.write_all(data)?;
    w.finish()?;
    Ok(())
}

pub fn read_savefile(dir_name: &str, file_name: &str) -> Result<impl std::io::Read> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    let save_dir_path = data_dir.join("saves").join(dir_name);
    let file_path = save_dir_path.join(file_name);

    let file = std::fs::File::open(&file_path)
        .with_context(|| format!("reading \"{}\"", file_path.display()))?;

    Ok(zstd::stream::read::Decoder::new(std::io::BufReader::new(
        file,
    ))?)
}

pub fn delete_savefile(dir_name: &str, file_name: &str) -> Result<()> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    let save_dir_path = data_dir.join("saves").join(dir_name);
    let file_path = save_dir_path.join(file_name);
    std::fs::remove_file(&file_path)
        .with_context(|| format!("remove \"{}\"", file_path.display()))?;
    Ok(())
}

pub fn delete_save_sub_dir(dir_name: &str) -> Result<()> {
    let data_dir = crate::platform::data_dir().context("cannot get data directory path")?;
    let save_dir_path = data_dir.join("saves").join(dir_name);
    std::fs::remove_dir_all(&save_dir_path)
        .with_context(|| format!("remove \"{}\"", save_dir_path.display()))?;
    Ok(())
}

pub fn save_sub_dirs() -> Result<Vec<(SavedTime, String)>> {
    let saves_dir_path = crate::platform::data_dir()
        .context("cannot get data directory path")?
        .join("saves");
    let mut dirs = Vec::new();

    for entry in std::fs::read_dir(&saves_dir_path)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                log::warn!("error in loading \"{}\": {}", saves_dir_path.display(), e);
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) => {
                log::warn!("error in loading \"{}\": {}", saves_dir_path.display(), e);
                continue;
            }
        };
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(e) => {
                log::warn!("error in loading \"{}\": {}", saves_dir_path.display(), e);
                continue;
            }
        };
        if !file_type.is_dir() {
            continue;
        }
        let Some(sub_dir_name) = entry
            .path()
            .file_name()
            .map(|path| path.to_string_lossy().into_owned())
        else {
            continue;
        };
        let modified = if let Ok(modified) = metadata.modified() {
            SavedTime::from(modified)
        } else {
            SavedTime::now()
        };
        dirs.push((modified, sub_dir_name));
    }

    dirs.sort_by_key(|(time, _)| std::cmp::Reverse(time.clone()));
    Ok(dirs)
}

pub fn save_sub_dir_files(dir_name: &str) -> Result<Vec<String>> {
    let dir_path = crate::platform::data_dir()
        .context("cannot get data directory path")?
        .join("saves")
        .join(dir_name);
    let mut files = Vec::new();

    for entry in std::fs::read_dir(&dir_path)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                log::warn!("error in loading \"{}\": {}", dir_path.display(), e);
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) => {
                log::warn!("error in loading \"{}\": {}", dir_path.display(), e);
                continue;
            }
        };
        if !file_type.is_file() {
            continue;
        }
        let Some(file_name) = entry
            .path()
            .file_name()
            .map(|path| path.to_string_lossy().into_owned())
        else {
            continue;
        };
        files.push(file_name);
    }

    Ok(files)
}

// pub fn init_rayon(num_threads: usize) {
//     rayon::ThreadPoolBuilder::new()
//         .num_threads(num_threads)
//         .build_global()
//         .unwrap();
// }

pub fn window_open() {}

pub fn window_close() {}

const WINDOW_CONFIG_SAVE_DELAY_SECS: f32 = 0.4;

pub fn window_resize(
    mut er: MessageReader<WindowResized>,
    primary: Query<Entity, With<PrimaryWindow>>,
    mut conf: ResMut<WindowConfig>,
    mut pending: Local<Option<(Timer, WindowConfig)>>,
    time: Res<Time<Real>>,
) {
    let maximized = bevy::winit::WINIT_WINDOWS
        .with_borrow(|windows| windows.windows.values().any(|w| w.is_maximized()));

    if let Ok(primary) = primary.single()
        && let Some(e) = er.read().filter(|e| e.window == primary).last()
    {
        let size = (e.width.round() as usize, e.height.round() as usize);
        let mut window = WindowConfig {
            size: conf.size,
            maximized: conf.maximized,
        };
        // Keep the last windowed size while maximized so unmaximizing restores it.
        if !maximized {
            window.size = size;
        }
        window.maximized = maximized;

        if *conf == window {
            *pending = None;
        } else if let Some((timer, pending_window)) = pending.as_mut() {
            timer.reset();
            *pending_window = window;
        } else {
            *pending = Some((
                Timer::from_seconds(WINDOW_CONFIG_SAVE_DELAY_SECS, bevy::time::TimerMode::Once),
                window,
            ));
        }
    }

    if let Some((timer, window)) = pending.as_mut()
        && timer.tick(time.delta()).just_finished()
    {
        *conf = window.clone();
        *pending = None;
    }
}

impl super::PreferredWindowResolution {
    pub fn get(window: Option<&WindowConfig>) -> Self {
        match window {
            Some(window) => Self {
                size: (window.size.0.max(1), window.size.1.max(1)),
                maximized: window.maximized,
            },
            None => Self::default(),
        }
    }
}

static LOG_FILE: std::sync::OnceLock<Arc<std::fs::File>> = std::sync::OnceLock::new();

pub fn init_log_file(path: PathBuf) {
    LOG_FILE
        .set(Arc::new(
            std::fs::File::create(path).expect("cannot create log file"),
        ))
        .unwrap();
}

pub fn log_plugin_custom_layer(_app: &mut bevy::prelude::App) -> Option<bevy::log::BoxedLayer> {
    LOG_FILE.get()?;

    use bevy::log::tracing;
    use bevy::log::tracing_subscriber::Layer;

    struct CaptureLayerVisitor<'a>(&'a mut Option<String>);
    impl tracing::field::Visit for CaptureLayerVisitor<'_> {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                *self.0 = Some(format!("{value:?}"));
            }
        }
    }

    struct CustomLayer;
    impl<S: tracing::Subscriber> Layer<S> for CustomLayer {
        fn on_event(
            &self,
            event: &bevy::log::tracing::Event<'_>,
            _ctx: bevy::log::tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() > bevy::log::Level::INFO {
                return;
            }
            let mut file = LOG_FILE.get().unwrap().clone();
            let mut message = None;
            event.record(&mut CaptureLayerVisitor(&mut message));
            let now = crate::time::format_utc_iso(std::time::SystemTime::now());
            let _ = write!(file, "{now}");
            let _ = write!(file, " {}", event.metadata().level());
            if let Some(message) = message {
                let _ = write!(file, " {message}");
            }
            let _ = writeln!(file);
        }
    }

    Some(Box::new(vec![
        bevy::log::tracing_subscriber::fmt::layer()
            .with_file(true)
            .boxed(),
        CustomLayer.boxed(),
    ]))
}
