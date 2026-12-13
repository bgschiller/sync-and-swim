use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

// Use ordinary reads/writes for cloud-backed source files. Avoid filesystem
// copy-offload operations, which some sync/virtual filesystems cannot support.
pub fn copy_chunk(source: &Path, destination: &Path) -> io::Result<u64> {
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut copied = 0;
    loop {
        let count = match input.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        copied += count as u64;
    }
    output.flush()?;
    Ok(copied)
}

// No actual split means no new part suffix (or container extension).
// Reprocessing an already-short part must keep the same destination name.
pub fn stage_unsplit(source: &Path, folder: &Path, output_name: &Path) -> io::Result<PathBuf> {
    let name = output_name
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing audio filename"))?;
    let destination = folder.join(name);
    copy_chunk(source, &destination)?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsplit_tracks_keep_names_and_do_not_accumulate_suffixes() {
        for name in [
            "12 - Chapter 11_part_0006.mp3",
            "Chapter 43.mp3",
            "Chapter.M4A",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join(name);
            std::fs::write(&source, b"audio unchanged").unwrap();
            let first = dir.path().join("first");
            let second = dir.path().join("second");
            std::fs::create_dir(&first).unwrap();
            std::fs::create_dir(&second).unwrap();
            let staged = stage_unsplit(&source, &first, Path::new(name)).unwrap();
            let repeated = stage_unsplit(&staged, &second, Path::new(name)).unwrap();
            assert_eq!(staged.file_name().unwrap(), source.file_name().unwrap());
            assert_eq!(repeated.file_name().unwrap(), source.file_name().unwrap());
            assert_eq!(std::fs::read(repeated).unwrap(), b"audio unchanged");
        }
    }
    #[test]
    fn unsplit_tracks_use_the_sanitized_transfer_name() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Book: Chapter.mp3");
        std::fs::write(&source, b"audio").unwrap();
        let output = dir.path().join("output");
        std::fs::create_dir(&output).unwrap();
        let staged = stage_unsplit(&source, &output, Path::new("Book_ Chapter.mp3")).unwrap();
        assert_eq!(staged.file_name().unwrap(), "Book_ Chapter.mp3");
    }
    #[test]
    fn copies_multiple_buffers_without_changing_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("chapter.mp3");
        let target = dir.path().join("chapter_part_0000.mp3");
        let bytes: Vec<u8> = (0..200_000).map(|i| (i % 251) as u8).collect();
        std::fs::write(&source, &bytes).unwrap();
        assert_eq!(copy_chunk(&source, &target).unwrap(), bytes.len() as u64);
        assert_eq!(std::fs::read(&target).unwrap(), bytes);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
    }
    #[test]
    fn reports_missing_input_and_refuses_existing_output() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        let target = dir.path().join("target");
        assert_eq!(
            copy_chunk(&source, &target).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        std::fs::write(&source, b"new").unwrap();
        std::fs::write(&target, b"keep").unwrap();
        assert_eq!(
            copy_chunk(&source, &target).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(target).unwrap(), b"keep");
    }
}
