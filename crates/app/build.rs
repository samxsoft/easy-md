//! Embed the Windows application icon and version metadata into `easy-md.exe`.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn find_rc(arch: &str) -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kit_arch = match arch {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    let roots = [
        env::var_os("WindowsSdkDir").map(PathBuf::from),
        Some(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10")),
        Some(PathBuf::from(r"C:\Program Files\Windows Kits\10")),
    ];
    let mut candidates = Vec::new();
    for root in roots.into_iter().flatten() {
        let bin = root.join("bin");
        let Ok(entries) = fs::read_dir(&bin) else {
            continue;
        };
        for entry in entries.flatten() {
            let candidate = entry.path().join(kit_arch).join("rc.exe");
            if candidate.is_file() {
                candidates.push(candidate);
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

fn escape_rc_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/easy-md.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let icon = manifest_dir.join("assets").join("easy-md.ico");
    if !icon.is_file() {
        println!(
            "cargo:warning=Missing Windows icon asset: {}",
            icon.display()
        );
        return;
    }

    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".to_owned());
    let Some(rc) = find_rc(&arch) else {
        println!("cargo:warning=Windows SDK rc.exe not found; skipping executable icon embedding");
        return;
    };

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    let rc_file = out_dir.join("easy-md.rc");
    let res_file = out_dir.join("easy-md.res");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_owned());
    let mut nums = version
        .split('.')
        .map(|part| part.parse::<u16>().unwrap_or(0));
    let major = nums.next().unwrap_or(0);
    let minor = nums.next().unwrap_or(1);
    let patch = nums.next().unwrap_or(0);

    let rc_source = format!(
        "1 ICON \"{}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {major},{minor},{patch},0\n\
         PRODUCTVERSION {major},{minor},{patch},0\n\
         FILEOS 0x40004\n\
         FILETYPE 0x1\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"040904B0\"\n\
             BEGIN\n\
               VALUE \"FileDescription\", \"Easy MD\"\n\
               VALUE \"InternalName\", \"easy-md\"\n\
               VALUE \"OriginalFilename\", \"easy-md.exe\"\n\
               VALUE \"ProductName\", \"Easy MD\"\n\
               VALUE \"ProductVersion\", \"{version}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x0409, 1200\n\
           END\n\
         END\n",
        escape_rc_path(&icon)
    );

    if let Err(err) = fs::write(&rc_file, rc_source) {
        println!("cargo:warning=Failed to write resource script: {err}");
        return;
    }

    let status = Command::new(&rc)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    match status {
        Ok(exit) if exit.success() => {
            println!("cargo:rustc-link-arg-bin=easy-md={}", res_file.display());
        }
        Ok(exit) => {
            println!("cargo:warning=rc.exe exited with status {exit}; skipping icon embedding");
        }
        Err(err) => {
            println!("cargo:warning=Failed to invoke rc.exe: {err}");
        }
    }
}
