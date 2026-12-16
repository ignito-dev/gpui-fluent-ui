//! `manifest`: what every approved case hashes to, on one platform, with a
//! digest of the set it was made from.

use std::path::{Path, PathBuf};

use clap::ArgMatches;
use fluent_atlas::bundle::{
    CaseManifest, SCHEMA_VERSION, approved_digest, environment_digest, write_json,
};
use fluent_atlas::{Atlas, sha256_hex};
use rayon::prelude::*;

use crate::dump::{check_platform, files_of_platform};

pub fn run(args: &ArgMatches) -> u8 {
    let approved_dir = PathBuf::from(args.get_one::<String>("approved-dir").expect("required"));
    let platform = args.get_one::<String>("platform").expect("required");
    let out = PathBuf::from(args.get_one::<String>("out").expect("required"));
    if let Err(error) = check_platform(platform) {
        eprintln!("{error:#}");
        return 1;
    }
    match make(&approved_dir, platform).and_then(|manifest| {
        write_json(&out, &manifest)?;
        Ok(manifest)
    }) {
        Ok(manifest) => {
            println!(
                "manifest of {} cases for {platform}, from {}: {}",
                manifest.cases.len(),
                approved_dir.join(platform).display(),
                out.display()
            );
            0
        }
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
    }
}

fn make(approved_dir: &Path, platform: &str) -> anyhow::Result<CaseManifest> {
    let digest = approved_digest(approved_dir, platform)?;
    let environment_sha256 = environment_digest(approved_dir, platform)?;
    let atlases = files_of_platform(approved_dir, platform)?;
    // One atlas at a time, on every core: decoding a platform is 3.9 GiB of
    // pixels, and hashing them another 4.5 GiB.
    let hashed: anyhow::Result<Vec<(String, String)>> = atlases
        .par_iter()
        .map(|(group, path)| {
            let Some(atlas) = Atlas::read_unchecked(path)? else {
                return Ok(Vec::new());
            };
            let set = group.split('/').next().unwrap_or(group);
            Ok(atlas
                .entries()
                .iter()
                .map(|entry| {
                    (
                        format!("{set}/{}", entry.name),
                        sha256_hex(&atlas.entry_sha256(entry)),
                    )
                })
                .collect())
        })
        .collect::<anyhow::Result<Vec<Vec<(String, String)>>>>()
        .map(|all| all.into_iter().flatten().collect());
    let cases = hashed?.into_iter().collect();
    Ok(CaseManifest {
        schema_version: SCHEMA_VERSION,
        platform: platform.to_string(),
        approved_digest: digest,
        environment_sha256,
        cases,
    })
}
