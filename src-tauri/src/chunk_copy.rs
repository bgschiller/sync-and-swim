use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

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

#[cfg(test)]
mod tests {
    use super::*;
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
