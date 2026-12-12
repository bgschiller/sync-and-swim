use crate::{audio_segment, transfer_paths, AudioFile};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::{Manager, Window};

#[derive(Deserialize)]
pub struct SplitOptions {
    pub minutes: u32,
    pub cut_at_silence: bool,
    pub save_path: Option<String>,
}

pub struct Prepared {
    pub files: Vec<AudioFile>,
    pub saved_path: Option<String>,
    // Keep temporary chunks alive until the ordered copy completes (also cleans up on error).
    _temporary: Option<tempfile::TempDir>,
}

fn seconds(minutes: u32) -> Result<i32, String> {
    if !(1..=120).contains(&minutes) {
        return Err("Choose a chunk length between 1 and 120 minutes".into());
    }
    Ok((minutes * 60) as i32)
}

fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

pub async fn prepare(
    files: &[AudioFile],
    destination: &Path,
    options: SplitOptions,
    window: &Window,
) -> Result<Prepared, String> {
    let duration = seconds(options.minutes)?;
    if files.is_empty() {
        return Err("Choose audio files to transfer".into());
    }
    // Resolve the target before any processing, without changing the headset.
    let destination = destination.canonicalize().map_err(|e| e.to_string())?;
    let save = options.save_path.as_deref().map(Path::new);
    let save = save
        .map(|p| {
            p.canonicalize()
                .map_err(|e| format!("Cannot open save folder: {}", e))
        })
        .transpose()?;
    if let Some(save) = &save {
        if overlaps(save, &destination) {
            return Err("Choose a save folder on your computer, separate from the headset".into());
        }
        for file in files {
            let mut source = PathBuf::from(&file.path)
                .canonicalize()
                .map_err(|e| e.to_string())?;
            source.pop();
            for _ in Path::new(&file.relative_path).components() {
                source.pop();
            }
            if overlaps(save, &source) {
                return Err("Choose a save folder separate from the source book folder".into());
            }
        }
    }
    let names: Vec<_> = files
        .iter()
        .map(|f| (f.relative_path.as_str(), f.name.as_str()))
        .collect();
    let paths = transfer_paths::destination_paths(&names)?;
    let book = Path::new(&files[0].path)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("Audiobook");
    let label = transfer_paths::destination_paths(&[("", book)])?.remove(0);
    let prefix = format!(
        "{}-chunks-",
        label.to_string_lossy().chars().take(80).collect::<String>()
    );
    let temporary = match &save {
        Some(dir) => tempfile::Builder::new().prefix(&prefix).tempdir_in(dir),
        None => {
            let cache = window
                .app_handle()
                .path()
                .app_cache_dir()
                .map_err(|e| format!("Cannot locate chunk cache: {}", e))?;
            std::fs::create_dir_all(&cache)
                .map_err(|e| format!("Cannot create chunk cache {}: {}", cache.display(), e))?;
            tempfile::Builder::new()
                .prefix("sync-swim-chunks-")
                .tempdir_in(cache)
        }
    }
    .map_err(|e| format!("Cannot create chunk folder: {}", e))?;
    let mut output = Vec::new();
    // Keep input order (including deliberate shuffle) and each chapter's parts together.
    for (index, (file, safe)) in files.iter().zip(paths).enumerate() {
        let scratch = temporary.path().join(format!(".staging-{}", index));
        let folder = scratch.to_str().ok_or("Invalid chunk folder")?;
        audio_segment::segment_audio_named(
            &file.path,
            folder,
            duration,
            options.cut_at_silence,
            window,
            index,
            files.len(),
            safe.file_name().and_then(|s| s.to_str()),
        )
        .await
        .map_err(|e| format!("Failed to split {}: {:#}", file.name, e))?;
        let mut parts: Vec<_> = std::fs::read_dir(&scratch)
            .map_err(|e| e.to_string())?
            .map(|p| p.map(|p| p.path()))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        parts.sort();
        if parts.is_empty() {
            return Err(format!("No chunks produced for {}", file.name));
        }
        for part in parts {
            let name = part
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("Invalid chunk name")?
                .to_string();
            let relative = safe.parent().unwrap_or(Path::new(""));
            let target = temporary.path().join(relative).join(&name);
            std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
            if target.exists() {
                return Err(format!("Chunk filename collision: {}", name));
            }
            std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
            output.push(AudioFile {
                name,
                path: target.to_string_lossy().into_owned(),
                relative_path: relative.to_string_lossy().into_owned(),
            });
        }
        std::fs::remove_dir(&scratch).map_err(|e| e.to_string())?;
    }
    // Validate the complete generated batch before touching the headset or preserving chunks.
    let names: Vec<_> = output
        .iter()
        .map(|f| (f.relative_path.as_str(), f.name.as_str()))
        .collect();
    transfer_paths::destination_paths(&names)?;
    if save.is_some() {
        let kept = temporary.into_path();
        log::info!("Saved split files in {}", kept.display());
        Ok(Prepared {
            files: output,
            saved_path: Some(kept.to_string_lossy().into_owned()),
            _temporary: None,
        })
    } else {
        Ok(Prepared {
            files: output,
            saved_path: None,
            _temporary: Some(temporary),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_chunk_duration() {
        assert_eq!(seconds(5).unwrap(), 300);
        assert!(seconds(0).is_err());
        assert!(seconds(u32::MAX).is_err());
    }
    #[test]
    fn detects_overlapping_folders_without_string_prefix_false_positives() {
        assert!(overlaps(Path::new("/books"), Path::new("/books/chunks")));
        assert!(overlaps(Path::new("/books/a"), Path::new("/books")));
        assert!(!overlaps(Path::new("/books"), Path::new("/books-other")));
    }
}
