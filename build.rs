use std::env;
use std::path::{Path, PathBuf};

const MOONLIGHT_COMMIT: &str = "b4ee1ce";

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn main() {
    let Some(manifest_dir) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        eprintln!("CARGO_MANIFEST_DIR is not set");
        std::process::exit(1);
    };
    let moonlight_dir = manifest_dir.join("vendor/moonlight-common-c");
    let header = moonlight_dir.join("src/Limelight.h");

    if !header.exists() {
        eprintln!(
            "vendor/moonlight-common-c is missing. Initialize the submodule at {MOONLIGHT_COMMIT} and rerun the build."
        );
        std::process::exit(1);
    }

    let version_path = manifest_dir.join("VERSION.json");
    let release_version = read_release_version(&version_path);
    println!("cargo:rustc-env=SUNLIGHT_VERSION={release_version}");
    println!("cargo:rerun-if-changed={}", version_path.display());

    println!("cargo:rerun-if-changed={}", header.display());
    println!(
        "cargo:rerun-if-changed={}",
        moonlight_dir.join("CMakeLists.txt").display()
    );

    let openssl_root = find_openssl_root();
    let dst = cmake::Config::new(&moonlight_dir)
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("OPENSSL_ROOT_DIR", &openssl_root)
        .build_target("moonlight-common-c")
        .build();

    let build_dir = dst.join("build");
    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!(
        "cargo:rustc-link-search=native={}",
        build_dir.join("enet").display()
    );
    println!(
        "cargo:rustc-link-search=native={}",
        Path::new(&openssl_root).join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=moonlight-common-c");
    println!("cargo:rustc-link-lib=static=enet");
    println!("cargo:rustc-link-lib=dylib=crypto");

    let Ok(bindings) = bindgen::Builder::default()
        .header(header.to_string_lossy())
        .clang_arg(format!("-I{}", moonlight_dir.join("src").display()))
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .derive_default(true)
        .generate()
    else {
        eprintln!("Failed to generate Limelight.h bindings");
        std::process::exit(1);
    };

    let Some(out_path) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        eprintln!("OUT_DIR is not set");
        std::process::exit(1);
    };
    if let Err(error) = bindings.write_to_file(out_path.join("limelight_bindings.rs")) {
        eprintln!("Failed to write limelight_bindings.rs: {error}");
        std::process::exit(1);
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn read_release_version(version_path: &Path) -> String {
    let Ok(content) = std::fs::read_to_string(version_path) else {
        eprintln!(
            "VERSION.json could not be read at {}",
            version_path.display()
        );
        std::process::exit(1);
    };

    let Some(version) = content
        .lines()
        .find_map(|line| {
            let trimmed = line.trim().trim_matches(',');
            trimmed
                .strip_prefix("\"version\"")
                .and_then(|rest| rest.trim_start().strip_prefix(':'))
                .map(str::trim)
                .and_then(|value| value.strip_prefix('"'))
                .and_then(|value| value.strip_suffix('"'))
        })
        .filter(|value| !value.is_empty())
    else {
        eprintln!("VERSION.json does not contain a non-empty version");
        std::process::exit(1);
    };

    version.to_string()
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn find_openssl_root() -> String {
    if let Ok(root) = env::var("OPENSSL_ROOT_DIR") {
        return root;
    }

    let candidates = [
        "/opt/homebrew/opt/openssl@3",
        "/usr/local/opt/openssl@3",
        "/opt/homebrew/opt/openssl",
        "/usr/local/opt/openssl",
    ];
    for candidate in candidates {
        if Path::new(candidate).exists() {
            return candidate.to_string();
        }
    }

    eprintln!("OpenSSL was not found. Install openssl@3 or set OPENSSL_ROOT_DIR.");
    std::process::exit(1);
}
