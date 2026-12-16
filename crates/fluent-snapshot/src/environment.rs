//! Which platform this is, and what on this machine decides how a capture
//! comes out.
//!
//! A capture is a function of the code and of the machine: the operating
//! system's text rasterizer, the GPU or software device the renderer draws
//! on, and on Windows the system's text gamma and contrast. Approved images
//! are compared to the pixel, so they belong to the machine they were made
//! on as far as any of those differ. [`describe`] names them, so that the
//! approved set can record where it was made and a failing run can say when
//! it is somewhere else.
//!
//! Everything here is best effort and read-only: a fact that cannot be found
//! is left out, never guessed.

use std::process::Command;

/// The platform's name in file paths and messages: `linux`, `macos` or
/// `windows`.
pub fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

/// What decides how a capture comes out on this machine, as `(name, value)`
/// lines: the operating system and its version, the processor architecture,
/// what the renderer draws on, and what rasterizes text.
pub fn describe() -> Vec<(&'static str, String)> {
    let mut facts = Vec::new();
    if let Some(system) = operating_system() {
        facts.push(("system", system));
    }
    facts.push(("architecture", std::env::consts::ARCH.to_string()));
    facts.extend(renderer());
    facts
}

/// [`describe`] as text, one `name: value` per line.
pub fn description() -> String {
    describe()
        .into_iter()
        .map(|(name, value)| format!("{name}: {value}\n"))
        .collect()
}

/// The trimmed standard output of a command, if it ran and succeeded.
fn output_of(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "linux")]
fn operating_system() -> Option<String> {
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    let name = release.lines().find_map(|line| {
        line.strip_prefix("PRETTY_NAME=")
            .map(|name| name.trim_matches('"').to_string())
    })?;
    Some(name)
}

#[cfg(target_os = "macos")]
fn operating_system() -> Option<String> {
    let version = output_of("sw_vers", &["-productVersion"])?;
    Some(match output_of("sw_vers", &["-buildVersion"]) {
        Some(build) => format!("macOS {version} ({build})"),
        None => format!("macOS {version}"),
    })
}

#[cfg(target_os = "windows")]
fn operating_system() -> Option<String> {
    // "Microsoft Windows [Version 10.0.26100.2314]"
    output_of("cmd", &["/c", "ver"])
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn operating_system() -> Option<String> {
    None
}

/// The Vulkan devices of the machine, from `vulkaninfo` where it is
/// installed. GPUI's renderer chooses among them and does not say which it
/// chose; with one device, a software one included, there is no choice.
#[cfg(target_os = "linux")]
fn renderer() -> Vec<(&'static str, String)> {
    let devices = output_of("vulkaninfo", &["--summary"]).map(|summary| {
        let field = |line: &str, name: &str| {
            line.trim()
                .strip_prefix(name)
                .and_then(|rest| rest.trim_start().strip_prefix('='))
                .map(|value| value.trim().to_string())
        };
        let mut devices: Vec<String> = Vec::new();
        for line in summary.lines() {
            if let Some(name) = field(line, "deviceName") {
                devices.push(name);
            } else if let Some(driver) = field(line, "driverInfo")
                && let Some(device) = devices.last_mut()
            {
                *device = format!("{device}, {driver}");
            }
        }
        devices.join("; ")
    });
    vec![
        (
            "renderer",
            match devices {
                Some(devices) if !devices.is_empty() => format!("wgpu on Vulkan: {devices}"),
                _ => "wgpu on Vulkan: device unknown (vulkaninfo is not installed)".to_string(),
            },
        ),
        (
            "text",
            "cosmic-text and swash, at the versions in Cargo.lock".to_string(),
        ),
    ]
}

#[cfg(target_os = "macos")]
fn renderer() -> Vec<(&'static str, String)> {
    let chipsets = output_of("system_profiler", &["SPDisplaysDataType"]).map(|profile| {
        profile
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Chipset Model:"))
            .map(|name| name.trim().to_string())
            .collect::<Vec<_>>()
            .join("; ")
    });
    vec![
        (
            "renderer",
            match chipsets {
                Some(chipsets) if !chipsets.is_empty() => format!("Metal: {chipsets}"),
                _ => "Metal: device unknown".to_string(),
            },
        ),
        ("text", "Core Text".to_string()),
    ]
}

#[cfg(target_os = "windows")]
fn renderer() -> Vec<(&'static str, String)> {
    crate::direct3d::describe()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn renderer() -> Vec<(&'static str, String)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_platform_is_one_of_the_three_and_the_description_is_lines() {
        assert!(["linux", "macos", "windows"].contains(&platform()));
        let facts = describe();
        assert!(facts.iter().any(|(name, _)| *name == "architecture"));
        for (name, value) in &facts {
            assert!(
                !value.is_empty() && !value.contains('\n'),
                "{name}: {value}"
            );
        }
        assert_eq!(description().lines().count(), facts.len());
    }
}
