//! "Instalar VB-Cable": downloads the official VB-Audio driver pack and starts its
//! setup as administrator, so friends don't have to find it themselves.
//!
//! VB-CABLE is donationware by VB-Audio (www.vb-cable.com). Their licensing page
//! allows distributing the package as is with another application as long as
//! users can see it is a VB-Audio product and can donate; the first-run guide
//! says so next to the button.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PACK_URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// Downloads and unpacks the driver pack into `dir`; returns the setup to run.
pub fn prepare(dir: &Path) -> Result<PathBuf, String> {
    let response = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(60))
        .build()
        .get(PACK_URL)
        .call()
        .map_err(|e| format!("não deu para baixar o VB-Cable ({e})"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("download do VB-Cable interrompido ({e})"))?;

    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    unzip(&bytes, dir).map_err(|e| format!("pacote do VB-Cable inválido ({e})"))?;
    let names: Vec<String> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let setup = pick_setup(&names, std::env::consts::ARCH)
        .ok_or("o pacote do VB-Cable não tem o instalador esperado")?;
    Ok(dir.join(setup))
}

fn unzip(bytes: &[u8], dir: &Path) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(bytes))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        // Only top-level files: the setup needs its .inf/.sys/.cat next to it.
        let Some(name) = file.enclosed_name() else {
            continue;
        };
        if file.is_dir() || name.components().count() != 1 {
            continue;
        }
        let mut out = fs::File::create(dir.join(name))?;
        io::copy(&mut file, &mut out)?;
    }
    Ok(())
}

/// The right setup for this PC: x64, ARM64 or 32-bit.
pub fn pick_setup<'a>(names: &'a [String], arch: &str) -> Option<&'a str> {
    let setups: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| {
            let l = n.to_lowercase();
            l.starts_with("vbcable_setup") && l.ends_with(".exe")
        })
        .collect();
    let has = |tag: &str| {
        setups
            .iter()
            .copied()
            .find(|n| n.to_lowercase().contains(tag))
    };
    match arch {
        "x86_64" => has("x64"),
        "aarch64" => has("arm64"),
        _ => None,
    }
    .or_else(|| {
        setups
            .iter()
            .copied()
            .find(|n| n.eq_ignore_ascii_case("VBCABLE_Setup.exe"))
    })
}

/// Starts the setup with the Windows "allow changes?" prompt.
#[cfg(windows)]
pub fn run_as_admin(setup: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let path = setup.display().to_string().replace('\'', "''");
    let status = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("Start-Process -FilePath '{path}' -Verb RunAs"),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("a instalação foi cancelada (é preciso clicar em Sim no aviso do Windows)".into())
    }
}

#[cfg(not(windows))]
pub fn run_as_admin(_setup: &Path) -> Result<(), String> {
    Err("o VB-Cable só existe para Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn picks_the_setup_for_this_pc() {
        let pack = names(&[
            "readme.txt",
            "vbMmeCable64_win7.inf",
            "VBCABLE_Setup.exe",
            "VBCABLE_Setup_x64.exe",
            "VBCABLE_Setup_ARM64.exe",
        ]);
        assert_eq!(pick_setup(&pack, "x86_64"), Some("VBCABLE_Setup_x64.exe"));
        assert_eq!(
            pick_setup(&pack, "aarch64"),
            Some("VBCABLE_Setup_ARM64.exe")
        );
        assert_eq!(pick_setup(&pack, "x86"), Some("VBCABLE_Setup.exe"));
        assert_eq!(pick_setup(&names(&["readme.txt"]), "x86_64"), None);
    }
}
