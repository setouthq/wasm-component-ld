//! fork (setouthq/rust O972): a `--component-type` path the link cannot read
//! names itself in the error, with the reason under it.
//!
//! rustc on a WASI host links in-process through this crate and passes each
//! `WASM_COMPONENT_TYPE_WIT_PATHS` entry as `--component-type`. That rustc
//! is built with `-Zfmt-debug=none`, which writes nothing for `{:?}`, so the
//! error used to read "unable to add component type " with the path gone.
//! The fork's CI (.github/workflows/fork-checks.yml, on every push to a
//! rust-* branch) runs this file a second time under `-Zfmt-debug=none`,
//! where the old `{wit_file:?}` text fails the first assertion.

use std::ffi::OsString;
use std::path::Path;
use wasm_component_ld::{LldStatus, run_from_args_with_lld_warnings};

/// Links a ready core module (the fake LLD writes it where the real one would
/// write its output) with `--component-type` `wit`, and returns the error.
fn link_with_component_type(dir: &Path, wit: &Path) -> anyhow::Error {
    let core = wat::parse_str(
        r#"(module
             (memory (export "memory") 1)
             (func (export "_start")))"#,
    )
    .unwrap();
    let output = dir.join("out.wasm");
    let args = [
        OsString::from("wasm-component-ld"),
        OsString::from("-o"),
        output.clone().into_os_string(),
        OsString::from("input.o"),
        OsString::from("--component-type"),
        wit.as_os_str().to_owned(),
    ];
    let err = run_from_args_with_lld_warnings(args, |invocation| {
        let argv = invocation.argv();
        let o = argv.iter().position(|a| a == "-o").expect("-o");
        std::fs::write(&argv[o + 1], &core)?;
        Ok(LldStatus::from_code(0))
    })
    .unwrap_err();
    assert!(!output.exists(), "a failed link wrote its output");
    err
}

fn chain(err: &anyhow::Error) -> Vec<String> {
    err.chain().map(|e| e.to_string()).collect()
}

/// The session never mounted the WIT folder (the reqwest rows' native
/// session left out `/.devenv`): the error names the path, and the cause
/// under it names it again with the OS's reason.
#[test]
fn a_missing_component_type_path_is_named() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp
        .path()
        .join(".devenv")
        .join("wit")
        .join("devenv-subprocess");
    let err = link_with_component_type(temp.path(), &missing);
    let chain = chain(&err);
    assert_eq!(
        chain[0],
        format!("unable to add component type \"{}\"", missing.display()),
        "{}",
        chain.join(" | ")
    );
    assert!(
        chain
            .iter()
            .any(|e| *e == format!("failed to read path for WIT [{}]", missing.display())),
        "{}",
        chain.join(" | ")
    );
    assert!(chain.len() >= 3, "no OS reason: {}", chain.join(" | "));
}

/// A WIT folder that is there but does not parse: the same first line, and
/// the parser's own message below it.
#[test]
fn an_unparsable_component_type_folder_is_named() {
    let temp = tempfile::tempdir().unwrap();
    let wit = temp.path().join("wit");
    std::fs::create_dir(&wit).unwrap();
    std::fs::write(
        wit.join("broken.wit"),
        "package foo:bar;\nworld w { import missing:pkg/x; }\n",
    )
    .unwrap();
    let err = link_with_component_type(temp.path(), &wit);
    let chain = chain(&err);
    assert_eq!(
        chain[0],
        format!("unable to add component type \"{}\"", wit.display()),
        "{}",
        chain.join(" | ")
    );
    assert!(chain.len() >= 2, "{}", chain.join(" | "));
}
