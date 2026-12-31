//! Cargo build-script mode for Blood 0.0.28's Windows COFF objects.
//!
//! The compiler's C exports, thread-local initialization and trap boundaries
//! are provided by its cdylib backend on Windows. The standalone IR backend
//! lacks those boundaries. Replace only the *final* DLL link with an archive
//! so the app can link the runtime and a host cancellation symbol together.
//! No DLL to distribute and no dependency on the compiler at run time.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

fn command(command: &mut Command) {
    let code = command
        .status()
        .expect("Launch Windows compiler or archiver");
    if !code.success() {
        process::exit(code.code().unwrap_or(1));
    }
}

pub fn driver() {
    let Some(compiler) = env::var_os("MEASURE_COFF_CC") else {
        return;
    };
    let args: Vec<_> = env::args().skip(1).collect();
    if !args.iter().any(|a| a == "-shared") {
        command(Command::new(compiler).args(&args));
        process::exit(0);
    }
    assert!(args.iter().any(|a| a.ends_with("-windows-msvc")));
    let out = Path::new(&args[args.iter().position(|v| v == "-o").expect("output") + 1]);
    let mut objects = Vec::new();
    for arg in &args {
        if let Some(response) = arg.strip_prefix('@') {
            for item in fs::read_to_string(response)
                .expect("Blood link arguments")
                .lines()
            {
                let name = item.trim().trim_matches('"');
                if !name.is_empty() && !name.ends_with(".res") {
                    objects.push(PathBuf::from(name));
                }
            }
        } else if arg.ends_with(".obj") || arg.ends_with(".o") {
            objects.push(PathBuf::from(arg));
        }
    }
    assert!(!objects.is_empty());
    let mut inputs = String::new();
    for path in &objects {
        assert!(
            path.is_file()
                && matches!(path.extension().and_then(|s| s.to_str()), Some("obj" | "o")),
            "Unrecognized COFF input {path:?}"
        );
        inputs.push_str(&format!(
            "\"{}\"\n",
            path.display().to_string().replace('\\', "/")
        ));
    }
    let list = out.with_extension("objects.rsp");
    fs::write(&list, inputs).expect("COFF input list");
    command(
        Command::new(env::var_os("MEASURE_COFF_AR").expect("llvm-ar"))
            .arg("rcs")
            .arg(out)
            .arg(format!("@{}", list.display())),
    );
    fs::remove_file(list).expect("Clean archive response");
    // Blood stages both outputs atomically. Use the same static archive at
    // both paths and keep just the requested library in the Cargo directory.
    if let Some(name) = args.iter().find_map(|s| s.strip_prefix("/IMPLIB:"))
        && Path::new(name) != out
    {
        fs::copy(out, name).expect("Stage Blood COFF library");
    }
    process::exit(0);
}
