use crate::assert_contains;
use crate::cli::{cargo_bin, pkg_name, run_cmd};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use svgdx::cli::{CliAction, parse_args};

#[test]
fn test_cmdline_bad_args() {
    let mut cmd = Command::new(cargo_bin());
    cmd.arg("-zyx");
    assert!(matches!(run_cmd(&mut cmd), Ok((2, _))));
}

#[test]
fn test_cmdline_help() {
    let mut cmd = Command::new(cargo_bin());
    cmd.arg("-h");
    let (code, out) = run_cmd(&mut cmd).unwrap();
    assert_eq!(code, 0);
    assert_contains!(out, "Usage");
}

#[test]
fn test_cmdline_config() {
    let config = parse_args([pkg_name(), "--help".into()]);
    assert!(matches!(config, Ok(CliAction::Help)));

    let mut tmpfile = TestTempFile::new();
    write!(tmpfile, r#"<svg><rect xy="0" wh="1"/></svg>"#).expect("tmpfile write failed");
    let config = parse_args([
        pkg_name(),
        "-i".into(),
        tmpfile.path().to_str().unwrap().into(),
    ])
    .expect("cmdline should be valid");
    svgdx::cli::run(config, "test").expect("run failed");

    let mut tmpfile = TestTempFile::new();
    write!(tmpfile, r#"<svg><rect xy="0" wh="1"/></svg>"#).expect("tmpfile write failed");
    let outfile = TestTempFile::new();
    let config = parse_args([
        pkg_name(),
        "-i".into(),
        tmpfile.path().to_str().unwrap().into(),
        "-o".into(),
        outfile.path().to_str().unwrap().into(),
    ])
    .expect("cmdline should be valid");
    svgdx::cli::run(config, "test").expect("run failed");
}

#[test]
fn test_cmdline_same_file() {
    let mut tmpfile = TestTempFile::new();
    write!(tmpfile, r#"<svg><rect xy="0" wh="1"/></svg>"#).expect("tmpfile write failed");

    let cwd = tmpfile.path().parent().unwrap();
    let filename = tmpfile.path().file_name().unwrap();

    // Different files: should succeed
    let mut cmd = Command::new(cargo_bin());
    cmd.current_dir(cwd).args([
        "-i",
        filename.to_str().unwrap(),
        "-o",
        &format!("./{}x", filename.to_str().unwrap()),
    ]);
    let (code, _) = run_cmd(&mut cmd).unwrap();
    assert_eq!(code, 0);

    // Same file (even with different 'spelling') - should fail.
    let mut cmd = Command::new(cargo_bin());
    cmd.current_dir(cwd).args([
        "-i",
        filename.to_str().unwrap(),
        "-o",
        &format!("./{}", filename.to_str().unwrap()),
    ]);
    let (code, _) = run_cmd(&mut cmd).unwrap();
    assert_eq!(code, 1);
}

#[test]
fn test_reformat() {
    let mut tmpfile = TestTempFile::new();
    write!(
        tmpfile,
        r#"
<svg>
<g>
<rect wh="2" text="
this
is
  some
text"/>


     <circle

r="2"/>


 </g>
</svg>
"#
    )
    .expect("tmpfile write failed");

    let expected = r#"
<svg>
  <g>
    <rect wh="2" text="
this
is
  some
text"/>

    <circle r="2"/>

  </g>
</svg>
"#;

    let outfile = TestTempFile::new();
    let config = parse_args([
        pkg_name(),
        "--reformat-only".into(),
        "-i".into(),
        tmpfile.path().to_str().unwrap().into(),
        "-o".into(),
        outfile.path().to_str().unwrap().into(),
    ])
    .expect("cmdline should be valid");
    svgdx::cli::run(config, "test").expect("run failed");

    let reformatted = std::fs::read_to_string(outfile.path()).expect("could not read outfile");
    assert_eq!(reformatted, expected);
}

#[test]
fn test_stdlib_inclusion() {
    // create tmp file requiring d:document *without* --no-stdlib...
    let mut tmpfile = TestTempFile::new();
    write!(tmpfile, r##"<svg><reuse href="#d:document"/></svg>"##).unwrap();
    let mut args = vec!["-i", tmpfile.path().to_str().unwrap(), "-o", "-"];
    let mut cmd = Command::new(cargo_bin());
    cmd.args(&args).stdout(Stdio::null());
    let (code, _) = run_cmd(&mut cmd).unwrap();
    assert_eq!(code, 0);

    // ... and with it (should error)
    let mut cmd = Command::new(cargo_bin());
    args.push("--no-stdlib");
    cmd.args(&args).stdout(Stdio::null());
    let (code, _) = run_cmd(&mut cmd).unwrap();
    assert_eq!(code, 1);
}

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestTempFile {
    path: PathBuf,
}

impl TestTempFile {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "svgdx-test-{}-{}.tmp",
            std::process::id(),
            TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        File::create_new(&path).expect("could not create tmpfile");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestTempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Write for TestTempFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        File::options().append(true).open(&self.path)?.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        File::options().append(true).open(&self.path)?.flush()
    }
}
