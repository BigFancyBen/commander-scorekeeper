//! Builds the web UI (web/, Vite) into OUT_DIR and writes `assets.rs`, a table
//! of every built file as `include_bytes!`, so the exe carries the whole app
//! and needs no files, server or network at run time.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    println!("cargo:rerun-if-changed=assets/commander.ico");
    write_resource();

    let web = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("web");
    for p in ["src", "index.html", "package.json", "package-lock.json", "vite.config.ts", "tsconfig.json"] {
        println!("cargo:rerun-if-changed=web/{p}");
    }
    let dist = PathBuf::from(env::var("OUT_DIR").unwrap()).join("web");

    if !web.join("node_modules").exists() {
        npm(&web, &["ci"]);
    }
    npm(&web, &["run", "build", "--", "--outDir", dist.to_str().unwrap()]);

    let mut files = Vec::new();
    collect(&dist, &dist, &mut files);
    files.sort();
    let mut table = String::from("pub static ASSETS: &[(&str, &[u8])] = &[\n");
    for (route, path) in &files {
        table.push_str(&format!("    ({route:?}, include_bytes!({path:?})),\n"));
    }
    table.push_str("];\n");
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("assets.rs"), table).unwrap();
}

/// The exe's icon and version info. The version comes from Cargo.toml, so a
/// release only has to change it there.
fn write_resource() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<&str> = version.split(['.', '-']).take(3).collect();
    let (major, minor, patch) = (nums[0], nums[1], nums[2]);
    let icon = manifest.join("assets").join("commander.ico");
    let rc = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Commander"
      VALUE "FileDescription", "Commander"
      VALUE "ProductName", "Commander"
      VALUE "InternalName", "Commander"
      VALUE "OriginalFilename", "Commander.exe"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        // rc.exe reads backslashes as escapes; it takes forward slashes as-is.
        icon = icon.display().to_string().replace('\\', "/"),
    );
    let path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("commander.rc");
    fs::write(&path, rc).unwrap();
    embed_resource::compile(&path, embed_resource::NONE).manifest_optional().unwrap();
}

fn npm(dir: &Path, args: &[&str]) {
    // npm is npm.cmd on Windows, which Command can only start through cmd.
    let status = Command::new("cmd")
        .arg("/C")
        .arg("npm")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("could not run npm: install Node.js 22+ and make sure npm is on PATH");
    if !status.success() {
        panic!("`npm {}` failed in {}", args.join(" "), dir.display());
    }
}

/// (URL path, absolute file path) for every file under `dir`.
fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push((format!("/{rel}"), path.to_string_lossy().into_owned()));
        }
    }
}
