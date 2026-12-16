//! Parsed CLI command AST decoded from self-hosted `cli.wasm::parse_argv`.

use crate::cli::init_cmd::InitMode;
use crate::cli::lint_cmd::LintProfile;
use crate::cli::plate_cmd::PlateAction;
use std::path::PathBuf;
use terrane::wasm::SmtMode;

pub(crate) enum CliOutcome {
    Command(Command),
    Print(String),
    UsageError(String),
}

pub(crate) enum Command {
    Check {
        file: PathBuf,
        json: bool,
    },
    Prove {
        file: PathBuf,
        json: bool,
        z3: String,
        smt_mode: Option<SmtMode>,
        overflow: bool,
        fn_filter: Vec<String>,
        no_cache: bool,
    },
    Graph {
        file: PathBuf,
        json: bool,
    },
    Emit {
        file: PathBuf,
        spec: Option<PathBuf>,
        out: PathBuf,
        component: bool,
        aot: bool,
        release: bool,
    },
    Build {
        target: Option<PathBuf>,
        out: Option<PathBuf>,
        component: bool,
        aot: bool,
        release: bool,
        verify: bool,
        z3: String,
        json: bool,
    },
    Run {
        target: Option<PathBuf>,
        spec: Option<PathBuf>,
        function: Option<String>,
        args: String,
        seed: u64,
        fuel: Option<u64>,
        json: bool,
        plate_args: Vec<String>,
        fs_root: Option<PathBuf>,
        fs_read_only: bool,
        release: bool,
    },
    Verify {
        spec: Option<PathBuf>,
        file: Option<PathBuf>,
        json: bool,
        z3: String,
        seed: u64,
        smt_mode: Option<SmtMode>,
        overflow: bool,
        self_hosted: bool,
    },
    Bootstrap {
        compiler_dir: PathBuf,
        out: PathBuf,
        check: bool,
    },
    Wit {
        spec: PathBuf,
    },
    Doc {
        plates_dir: Option<PathBuf>,
        out: PathBuf,
        logo: Option<PathBuf>,
        json: bool,
    },
    Lex {
        file: PathBuf,
        json: bool,
    },
    Parse {
        file: PathBuf,
        json: bool,
    },
    Plate {
        action: PlateAction,
    },
    Mcp,
    Init {
        name: Option<String>,
        mode: InitMode,
        force: bool,
        json: bool,
    },
    StdList {
        filter: Option<String>,
        plates_dir: Option<PathBuf>,
        json: bool,
    },
    Test {
        target: Option<PathBuf>,
        filter: Option<String>,
        plates_dir: Option<PathBuf>,
        z3: String,
        seed: u64,
        json: bool,
    },
    Serve {
        target: Option<PathBuf>,
        host: Option<String>,
        port: Option<u16>,
        verify: bool,
        z3: String,
        fs_root: Option<PathBuf>,
        fs_read_only: bool,
        release: bool,
    },
    Lint {
        paths: Vec<PathBuf>,
        profile: LintProfile,
        json: bool,
    },
    OpenApi {
        target: Option<PathBuf>,
        out: Option<PathBuf>,
    },
}
