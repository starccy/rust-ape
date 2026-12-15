//! Settings that travel inside the executable.
//!
//! `ape::writable_zip!()` links the fork's zipos-write.c, which turns a
//! write under /zip into a rewrite of the binary's own zip store. The
//! example keeps a run counter there, so every run changes the file it
//! was started from.

use std::fs;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};

ape::writable_zip!();

const DIR: &str = "/zip/zip_write";

fn main() {
    let count_path = format!("{DIR}/count");
    let runs: u32 = match fs::read_to_string(&count_path) {
        Ok(s) => s.trim().parse().expect("count is a number"),
        Err(e) if e.kind() == ErrorKind::NotFound => 0,
        Err(e) => panic!("read {count_path}: {e}"),
    };
    println!("earlier runs: {runs}");

    match fs::create_dir(DIR) {
        Ok(()) => assert_eq!(runs, 0),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        // a read-only install location, nothing to show then
        Err(e) if e.kind() == ErrorKind::ReadOnlyFilesystem => {
            println!("the executable's directory is read-only: {e}");
            println!("\nzip_write ok");
            return;
        }
        Err(e) => panic!("create_dir {DIR}: {e}"),
    }

    fs::write(&count_path, format!("{}\n", runs + 1)).expect("write count");
    assert_eq!(
        fs::read_to_string(&count_path).unwrap().trim(),
        (runs + 1).to_string()
    );

    // the usual save: write beside the file, then rename over it
    let cfg = format!("{DIR}/config.toml");
    let tmp = format!("{DIR}/config.toml.tmp");
    fs::write(&tmp, format!("runs = {}\n", runs + 1)).expect("write tmp");
    fs::rename(&tmp, &cfg).expect("rename");
    assert!(fs::metadata(&tmp).is_err());
    assert_eq!(
        fs::read_to_string(&cfg).unwrap(),
        format!("runs = {}\n", runs + 1)
    );

    // append, and an edit in place
    let log = format!("{DIR}/log");
    let mut f = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&log)
        .expect("open log");
    writeln!(f, "run {}", runs + 1).unwrap();
    drop(f);
    let lines = fs::read_to_string(&log).unwrap().lines().count() as u32;
    assert_eq!(lines, runs + 1);

    let mut f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&log)
        .expect("reopen log");
    let mut first = [0u8; 3];
    f.read_exact(&mut first).unwrap();
    // an earlier run already capitalized it
    assert!(first.eq_ignore_ascii_case(b"run"));
    f.seek(SeekFrom::Start(0)).unwrap();
    f.write_all(b"RUN").unwrap();
    drop(f);
    assert!(fs::read_to_string(&log).unwrap().starts_with("RUN 1\n"));

    // directories
    let sub = format!("{DIR}/scratch");
    fs::create_dir_all(format!("{sub}/a/b")).expect("create_dir_all");
    fs::write(format!("{sub}/a/b/file"), b"x").unwrap();
    let names: Vec<_> = fs::read_dir(format!("{sub}/a"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["b"]);
    fs::remove_dir_all(&sub).expect("remove_dir_all");
    assert!(fs::metadata(&sub).is_err());

    let exe = std::env::current_exe().expect("current_exe");
    println!(
        "stored in {} ({} bytes)",
        exe.display(),
        fs::metadata(&exe).map(|m| m.len()).unwrap_or(0)
    );
    println!("\nzip_write ok");
}
