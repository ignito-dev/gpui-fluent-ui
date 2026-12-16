//! `verify-store`: every approved atlas, read and checked against its index,
//! on every core.

use std::path::PathBuf;
use std::time::Instant;

use clap::ArgMatches;
use fluent_atlas::Atlas;
use rayon::prelude::*;

use crate::dump::{PLATFORMS, check_platform};

pub fn run(args: &ArgMatches) -> u8 {
    let approved_dir = PathBuf::from(args.get_one::<String>("approved-dir").expect("required"));
    let platforms: Vec<String> = match args.get_one::<String>("platforms") {
        Some(list) => list
            .split(',')
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect(),
        None => PLATFORMS.iter().map(|name| name.to_string()).collect(),
    };
    for platform in &platforms {
        if let Err(error) = check_platform(platform) {
            eprintln!("{error:#}");
            return 1;
        }
    }

    // Both halves of an atlas, normalized to its picture: a `.txt` with no
    // `.png` beside it is an orphan the read must report, not a file to
    // skip.
    let mut atlases: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();
    for platform in &platforms {
        let platform_dir = approved_dir.join(platform);
        let Ok(sets) = std::fs::read_dir(&platform_dir) else {
            eprintln!("no approved set at {}", platform_dir.display());
            return 1;
        };
        for set in sets.flatten() {
            let Ok(files) = std::fs::read_dir(set.path()) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                match path.extension().and_then(|extension| extension.to_str()) {
                    Some("png") => {
                        atlases.insert(path);
                    }
                    Some("txt") => {
                        atlases.insert(path.with_extension("png"));
                    }
                    _ => {}
                }
            }
        }
    }
    let mut atlases: Vec<PathBuf> = atlases.into_iter().collect();
    // Largest first, by the PNG on disk: the biggest sheets are a hundred
    // times the smallest, and read last they leave one core working while
    // the others are done. Rayon's work stealing keeps the small ones even.
    atlases.sort_by_key(|path| {
        std::cmp::Reverse(std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0))
    });
    if atlases.is_empty() {
        eprintln!("no atlas under {}", approved_dir.display());
        return 1;
    }

    let started = Instant::now();
    let problems: Vec<String> = atlases
        .par_iter()
        .filter_map(|path| match Atlas::read(path) {
            Ok(Some(_)) => None,
            Ok(None) => Some(format!("{} is an index with no picture", path.display())),
            Err(error) => Some(format!("{error:#}")),
        })
        .collect();
    let elapsed = started.elapsed();

    for problem in &problems {
        println!("{problem}");
    }
    println!(
        "verified {} of {} atlases in {:.2?}: {}",
        atlases.len() - problems.len(),
        atlases.len(),
        elapsed,
        if problems.is_empty() {
            "every atlas agrees with its index".to_string()
        } else {
            format!("{} atlases disagree with their index", problems.len())
        }
    );
    if problems.is_empty() { 0 } else { 1 }
}
