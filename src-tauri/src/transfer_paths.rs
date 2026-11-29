use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

// The headphones use FAT even when the source files live on a Linux filesystem.
fn fat_component(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if c <= '\u{1f}' || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = replaced.trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        return "_".to_string();
    }
    let stem = trimmed.split('.').next().unwrap().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        format!("_{}", trimmed)
    } else {
        trimmed.to_string()
    }
}

// Plan the entire batch before replace mode deletes anything. Different source
// names may become identical after sanitizing, or differ only by case on FAT.
pub fn destination_paths(files: &[(&str, &str)]) -> Result<Vec<PathBuf>, String> {
    let mut seen = HashSet::new();
    let mut paths = Vec::with_capacity(files.len());
    for &(relative_path, name) in files {
        let mut path = PathBuf::new();
        for component in Path::new(relative_path).components() {
            match component {
                Component::Normal(part) => {
                    path.push(fat_component(part.to_str().ok_or("Invalid folder name")?))
                }
                _ => return Err(format!("Invalid relative path: {}", relative_path)),
            }
        }
        path.push(fat_component(name));
        let key = path.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            return Err(format!(
                "Multiple files map to the same headphone filename: {}. Rename the source files or folders before transferring.",
                path.display()
            ));
        }
        paths.push(path);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_libation_names_and_nested_folders() {
        let paths = destination_paths(&[(
            "Author/Book: Subtitle",
            "Book: Subtitle - 046 - Chapter_43.mp3",
        )])
        .unwrap();
        assert_eq!(
            paths,
            vec![PathBuf::from(
                "Author/Book_ Subtitle/Book_ Subtitle - 046 - Chapter_43.mp3"
            )]
        );
    }

    #[test]
    fn handles_fat_characters_and_reserved_names() {
        assert_eq!(
            fat_component("a<>:\"/\\|?*\u{0}\u{1f}.mp3"),
            "a___________.mp3"
        );
        assert_eq!(fat_component("CON.mp3"), "_CON.mp3");
        assert_eq!(fat_component("lpt9.wav"), "_lpt9.wav");
        assert_eq!(fat_component("track. "), "track");
        assert_eq!(fat_component("..."), "_");
    }

    #[test]
    fn preserves_valid_names_and_extensions() {
        assert_eq!(
            fat_component("Íslenska - Chapter_43.MP3"),
            "Íslenska - Chapter_43.MP3"
        );
        assert_eq!(fat_component("COM10.mp3"), "COM10.mp3");
    }

    #[test]
    fn rejects_sanitized_and_case_insensitive_collisions() {
        assert!(destination_paths(&[("", "Book:1.mp3"), ("", "Book?1.mp3")]).is_err());
        assert!(destination_paths(&[("Book", "Track.mp3"), ("book", "track.MP3")]).is_err());
        assert!(destination_paths(&[("Book:", "a.mp3"), ("Book?", "a.mp3")]).is_err());
    }

    #[test]
    fn rejects_paths_outside_the_destination() {
        assert!(destination_paths(&[("../outside", "a.mp3")]).is_err());
        assert!(destination_paths(&[("/outside", "a.mp3")]).is_err());
    }
}
