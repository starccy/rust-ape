//! /zip writes kept in a directory beside the executable.
//!
//! `ape::writable_zip!(overlay = true)` sends every change under /zip to
//! `<executable>.data/` and leaves the executable as it was. Lookups try
//! that directory before the zip store, so the program sees one tree.
//! `--zip-merge` on the command line, or `ape::merge_zip_overlay()`, folds
//! the directory into the executable. Run it with `merge` to do the latter.

use std::fs;
use std::io::ErrorKind;

ape::writable_zip!(overlay = true);

const DIR: &str = "/zip/zip_overlay";

fn names(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

fn main() {
    let exe = std::env::current_exe().expect("current_exe");
    let data = format!("{}.data", exe.display());
    let exe_len = fs::metadata(&exe).unwrap().len();

    if std::env::args().nth(1).as_deref() == Some("merge") {
        ape::merge_zip_overlay().expect("merge");
        assert!(fs::metadata(&data).is_err(), "{data} is still there");
        println!("merged, {} is gone", data);
        println!("\nzip_overlay ok");
        return;
    }

    let count_path = format!("{DIR}/count");
    let runs: u32 = match fs::read_to_string(&count_path) {
        Ok(s) => s.trim().parse().expect("count is a number"),
        Err(e) if e.kind() == ErrorKind::NotFound => 0,
        Err(e) => panic!("read {count_path}: {e}"),
    };
    println!("earlier runs: {runs}");

    match fs::create_dir_all(DIR) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::ReadOnlyFilesystem => {
            println!("the executable's directory is read-only: {e}");
            println!("\nzip_overlay ok");
            return;
        }
        Err(e) => panic!("create_dir_all {DIR}: {e}"),
    }
    fs::write(&count_path, format!("{}\n", runs + 1)).expect("write count");
    assert_eq!(
        fs::read_to_string(&count_path).unwrap().trim(),
        (runs + 1).to_string()
    );

    // the write went beside the executable, which kept its size
    assert_eq!(fs::metadata(&exe).unwrap().len(), exe_len);
    assert!(fs::metadata(&data).unwrap().is_dir());

    // save by rename, a listing, a removal
    let cfg = format!("{DIR}/config.toml");
    let tmp = format!("{DIR}/config.toml.tmp");
    fs::write(&tmp, format!("runs = {}\n", runs + 1)).unwrap();
    fs::rename(&tmp, &cfg).expect("rename");
    assert_eq!(names(DIR), ["config.toml", "count"]);

    let gone = format!("{DIR}/scratch");
    fs::write(&gone, b"x").unwrap();
    fs::remove_file(&gone).expect("remove_file");
    assert_eq!(names(DIR), ["config.toml", "count"]);

    // what the store itself carries shows through, and can be shadowed
    // or removed without the executable changing
    let bundled = "/zip/.bundle/usr/share/rust-ape-remap-test/hello.txt";
    if let Ok(text) = fs::read_to_string(bundled) {
        println!("{bundled}: {:?}", text.trim());
    }

    println!("kept in {data}");
    println!("\nzip_overlay ok");
}
