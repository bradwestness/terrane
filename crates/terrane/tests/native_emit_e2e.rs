//! End-to-end differential execution tests for Terrane's self-hosted dual-target native AOT
//! backend (`plates/native/{macho,elf64,emit}.trn.v.md`), compiling verified `.trn` modules directly
//! into standalone self-signed Apple Silicon ARM64 Mach-O and static Linux x86-64 ELF64 executables
//! (zero C compiler, zero linker, zero `codesign`) and executing them natively on the host OS.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use terrane::smt::Z3Config;
use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{OutputKind, RunConfig, WasmArg, run_wasm_args};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn exe_path(dir: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{name}.exe"))
    } else {
        dir.join(name)
    }
}

struct TargetCompilers {
    arm64_macho: Vec<u8>,
    x86_64_elf: Vec<u8>,
    arm64_elf: Vec<u8>,
    x86_64_pe: Vec<u8>,
}

fn verify_and_emit_target_plate(plate_rel: &str) -> Vec<u8> {
    let root = repo_root();
    let spec_path = root.join(format!("plates/native/{plate_rel}/emit.trn.v.md"));
    let spec_src = fs::read_to_string(&spec_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", spec_path.display()));
    let spec = parse_spec(&spec_src).unwrap_or_else(|e| panic!("parse {plate_rel} spec: {e:?}"));
    let mod_src = terrane::spec::read_module_source(
        &root.join(format!("plates/native/{plate_rel}/.trn/emit")),
    )
    .unwrap_or_else(|e| panic!("read {plate_rel} module: {e}"));
    let module = terrane::wasm::parse_module(&mod_src)
        .unwrap_or_else(|e| panic!("parse {plate_rel} module: {e}"));
    let roots = vec![root.join("plates")];
    let cfg = VerifyConfig {
        z3: Z3Config::default(),
        plate_search_roots: roots.clone(),
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(
        report.passed,
        "native/{plate_rel}/emit failed verification: {:#?}",
        report.failures
    );
    let linked = terrane::spec::resolve_and_link(&spec, &module, &roots)
        .unwrap_or_else(|e| panic!("resolve and link {plate_rel}: {e:#?}"));
    terrane::wasm::emit_wasm(&linked.module)
        .unwrap_or_else(|e| panic!("emit {plate_rel} wasm: {e}"))
}

fn verify_and_emit_native_compiler() -> TargetCompilers {
    TargetCompilers {
        arm64_macho: verify_and_emit_target_plate("arm64_macho"),
        x86_64_elf: verify_and_emit_target_plate("x86_64_elf"),
        arm64_elf: verify_and_emit_target_plate("arm64_elf"),
        x86_64_pe: verify_and_emit_target_plate("x86_64_pe"),
    }
}

fn compile_native(compiler_wasm: &[u8], export: &str, src: &str) -> Result<Vec<u8>, String> {
    let cfg = RunConfig {
        fuel_limit: 200_000_000,
        ..RunConfig::default()
    };
    let res = run_wasm_args(
        compiler_wasm,
        export,
        &[WasmArg::Bytes(src.as_bytes())],
        OutputKind::Bytes,
        &cfg,
    )
    .map_err(|e| format!("{export} runtime error: {e}"))?;
    let out = res
        .output_bytes
        .ok_or_else(|| format!("{export} returned no bytes"))?;
    let (&status, payload) = out
        .split_first()
        .ok_or_else(|| format!("{export} returned empty output"))?;
    if status == 0 {
        Ok(payload.to_vec())
    } else {
        Err(String::from_utf8_lossy(payload).into_owned())
    }
}

fn assert_valid_macho_arm64(bin: &[u8]) {
    assert!(
        bin.len() > 0x4000,
        "Mach-O must exceed 16 KB page + signature, got {} B",
        bin.len()
    );
    assert_eq!(
        u32::from_le_bytes(bin[0..4].try_into().unwrap()),
        0xfeed_facf,
        "expected MH_MAGIC_64"
    );
    assert_eq!(
        u32::from_le_bytes(bin[4..8].try_into().unwrap()),
        0x0100_000c,
        "expected CPU_TYPE_ARM64"
    );
    // Locate LC_CODE_SIGNATURE (cmd = 29) to find exact SuperBlob offset for any binary size.
    let ncmds = u32::from_le_bytes(bin[16..20].try_into().unwrap()) as usize;
    let mut off = 32usize;
    let mut cs_off = None;
    for _ in 0..ncmds {
        let cmd = u32::from_le_bytes(bin[off..off + 4].try_into().unwrap());
        let cmdsize = u32::from_le_bytes(bin[off + 4..off + 8].try_into().unwrap()) as usize;
        if cmd == 29 {
            cs_off = Some(u32::from_le_bytes(bin[off + 8..off + 12].try_into().unwrap()) as usize);
            break;
        }
        off += cmdsize;
    }
    let page_aligned = cs_off.expect("expected LC_CODE_SIGNATURE load command");
    assert_eq!(
        u32::from_be_bytes(bin[page_aligned..page_aligned + 4].try_into().unwrap()),
        0xfade_0cc0,
        "expected CSMAGIC_EMBEDDED_SIGNATURE SuperBlob"
    );
    assert_eq!(
        u32::from_be_bytes(
            bin[page_aligned + 20..page_aligned + 24]
                .try_into()
                .unwrap()
        ),
        0xfade_0c02,
        "expected CSMAGIC_CODEDIRECTORY"
    );
}

fn assert_valid_elf64_x86_64(bin: &[u8]) {
    assert!(bin.len() > 120, "ELF64 must exceed 120-byte header");
    assert_eq!(&bin[0..4], b"\x7fELF", "expected ELF magic");
    assert_eq!(bin[4], 2, "expected ELFCLASS64");
    assert_eq!(
        u16::from_le_bytes(bin[16..18].try_into().unwrap()),
        2,
        "expected ET_EXEC"
    );
    assert_eq!(
        u16::from_le_bytes(bin[18..20].try_into().unwrap()),
        62,
        "expected EM_X86_64"
    );
    assert_eq!(
        u64::from_le_bytes(bin[24..32].try_into().unwrap()),
        0x40_0078,
        "expected e_entry = 0x400078"
    );
}

fn assert_valid_elf64_arm64(bin: &[u8]) {
    assert!(bin.len() > 4096, "ARM64 ELF64 must exceed 4 KB header pad");
    assert_eq!(&bin[0..4], b"\x7fELF", "expected ELF magic");
    assert_eq!(bin[4], 2, "expected ELFCLASS64");
    assert_eq!(
        u16::from_le_bytes(bin[16..18].try_into().unwrap()),
        2,
        "expected ET_EXEC"
    );
    assert_eq!(
        u16::from_le_bytes(bin[18..20].try_into().unwrap()),
        183,
        "expected EM_AARCH64"
    );
    assert_eq!(
        u64::from_le_bytes(bin[24..32].try_into().unwrap()),
        0x40_1000,
        "expected e_entry = 0x401000"
    );
}

fn assert_valid_pe64_x86_64(bin: &[u8]) {
    assert!(bin.len() >= 1024, "PE64 must exceed 1024 bytes");
    assert_eq!(&bin[0..2], b"MZ", "expected DOS MZ magic");
    let pe_off = u32::from_le_bytes(bin[60..64].try_into().unwrap()) as usize;
    assert_eq!(pe_off, 64, "expected e_lfanew = 64");
    assert_eq!(&bin[pe_off..pe_off + 4], b"PE\0\0", "expected PE signature");
    assert_eq!(
        u16::from_le_bytes(bin[pe_off + 4..pe_off + 6].try_into().unwrap()),
        0x8664,
        "expected IMAGE_FILE_MACHINE_AMD64"
    );
    assert_eq!(
        u16::from_le_bytes(bin[pe_off + 6..pe_off + 8].try_into().unwrap()),
        2,
        "expected 2 PE sections (.text, .idata)"
    );
    assert_eq!(
        u16::from_le_bytes(bin[pe_off + 24..pe_off + 26].try_into().unwrap()),
        0x020b,
        "expected PE32+ magic 0x020B"
    );
    assert!(
        bin.windows(12).any(|w| w == b"kernel32.dll"),
        "PE64 .idata must import kernel32.dll"
    );
    assert!(
        bin.windows(10).any(|w| w == b"ws2_32.dll"),
        "PE64 .idata must import ws2_32.dll"
    );
}

fn run_native_binary(bin: &[u8], tag: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("terrane_native_{}_{}", std::process::id(), tag));
    let _ = fs::create_dir_all(&dir);
    let exe_name = if cfg!(windows) { "prog.exe" } else { "prog" };
    let exe = dir.join(exe_name);
    fs::write(&exe, bin).expect("write native executable");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).expect("chmod +x");
    }
    let out = Command::new(&exe)
        .output()
        .unwrap_or_else(|e| panic!("failed to execute {}: {e}", exe.display()));
    let _ = fs::remove_dir_all(&dir);
    let code = out
        .status
        .code()
        .unwrap_or_else(|| panic!("native process '{tag}' terminated by signal: {out:?}"));
    let stdout = String::from_utf8(out.stdout).expect("UTF-8 stdout");
    (code, stdout)
}

fn check_program(
    compilers: &TargetCompilers,
    tag: &str,
    src: &str,
    want_exit: i32,
    want_stdout: &str,
) {
    let macho = compile_native(&compilers.arm64_macho, "emit_native_macho_arm64", src)
        .unwrap_or_else(|e| panic!("ARM64 Mach-O compile failed for {tag}: {e}"));
    assert_valid_macho_arm64(&macho);

    let elf = compile_native(&compilers.x86_64_elf, "emit_native_elf64_x86_64", src)
        .unwrap_or_else(|e| panic!("x86-64 ELF64 compile failed for {tag}: {e}"));
    assert_valid_elf64_x86_64(&elf);

    let arm_elf = compile_native(&compilers.arm64_elf, "emit_native_elf64_arm64", src)
        .unwrap_or_else(|e| panic!("ARM64 ELF64 compile failed for {tag}: {e}"));
    assert_valid_elf64_arm64(&arm_elf);

    let pe = compile_native(&compilers.x86_64_pe, "emit_native_pe64_x86_64", src)
        .unwrap_or_else(|e| panic!("x86-64 PE64 compile failed for {tag}: {e}"));
    assert_valid_pe64_x86_64(&pe);

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let (code, stdout) = run_native_binary(&macho, tag);
        assert_eq!(
            (code, stdout.as_str()),
            (want_exit, want_stdout),
            "ARM64 Mach-O mismatch for {tag}"
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let (code, stdout) = run_native_binary(&elf, tag);
        assert_eq!(code, want_exit, "x86-64 ELF64 exit code mismatch for {tag}");
        assert_eq!(
            stdout, want_stdout,
            "x86-64 ELF64 stdout mismatch for {tag}"
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        let (code, stdout) = run_native_binary(&arm_elf, tag);
        assert_eq!(code, want_exit, "ARM64 ELF64 exit code mismatch for {tag}");
        assert_eq!(stdout, want_stdout, "ARM64 ELF64 stdout mismatch for {tag}");
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let (code, stdout) = run_native_binary(&pe, tag);
        assert_eq!(code, want_exit, "x86-64 PE64 exit code mismatch for {tag}");
        assert_eq!(stdout, want_stdout, "x86-64 PE64 stdout mismatch for {tag}");
    }

    let _ = (want_exit, want_stdout, Path::new(""));
}

#[test]
fn native_emit_compiles_and_executes_arm64_macho_and_x86_64_elf64() {
    let compiler_wasm = verify_and_emit_native_compiler();

    // 1. Constants, signed arithmetic, bitwise ops, comparisons, short-circuit, elif, select.
    let prog_arith = r"
(module prog/arith
  (const BASE i64 30)
  (fn main (params) (eff) (ret i64)
    (body
      (let a (add BASE (mul 3 4)))
      (let b (div (sub (rem 47 10) (neg 3)) 2))
      (let c (band (bnot 0) (bxor (bor 12 3) 7)))
      (let ok (and (lt 2 5) (or false (ge a 42)) (not (eq b 0))))
      (let mut_res (select ok (add (shl 1 3) (shr_u 16 2)) 99))
      (if (eq c 999)
        (then (ret 1))
        (elif (eq mut_res 12) (then (ret (add BASE mut_res))))
        (else (ret 2))))))
";
    check_program(&compiler_wasm, "arith", prog_arith, 42, "");

    // 2. While loop with inv/decreases, let_mut/set, continue, and break.
    let prog_loop = r"
(module prog/loop
  (fn main (params) (eff) (ret i64)
    (body
      (let_mut i 0)
      (let_mut sum 0)
      (while
        (inv (ge i 0))
        (decreases (sub 100 i))
        (lt i 100)
        (set i (add i 1))
        (if (gt i 15) (then (break)))
        (if (eq (rem i 2) 0) (then (continue)))
        (set sum (add sum i)))
      (ret sum))))
";
    check_program(&compiler_wasm, "loop", prog_loop, 64, "");

    // 3. Multi-function recursion (fib(10) = 55) + 6-parameter helper call.
    let prog_calls = r"
(module prog/calls
  (fn fib (params (val n i64)) (eff) (ret i64)
    (body
      (if (le n 1) (then (ret n)))
      (ret (add (call fib (sub n 1)) (call fib (sub n 2))))))
  (fn weighted6 (params (val a i64) (val b i64) (val c i64) (val d i64) (val e i64) (val f i64)) (eff) (ret i64)
    (body
      (ret (add (add (mul a 1) (mul b 2)) (add (mul c 3) (add (mul d 4) (add (mul e 5) (mul f 6))))))))
  (fn main (params) (eff) (ret i64)
    (body
      (let f10 (call fib 10))
      (let w (call weighted6 1 2 3 4 5 6))
      (ret (rem (add f10 w) 100)))))
";
    // fib(10) = 55; weighted6(1..6) = 1+4+9+16+25+36 = 91; (55+91)%100 = 46
    check_program(&compiler_wasm, "calls", prog_calls, 46, "");

    // 4. Native OS stdout syscalls (`io.write_bytes` + `io.write_i64` including i64::MIN).
    let prog_io = r#"
(module prog/io
  (fn main (params) (eff io) (ret i64)
    (body
      (do (host io.write_bytes "terrane native: "))
      (do (host io.write_i64 0))
      (do (host io.write_bytes ","))
      (do (host io.write_i64 123456))
      (do (host io.write_bytes ","))
      (do (host io.write_i64 -42))
      (do (host io.write_bytes ","))
      (do (host io.write_i64 -9223372036854775808))
      (do (host io.write_bytes "\n"))
      (ret 7))))
"#;
    check_program(
        &compiler_wasm,
        "io",
        prog_io,
        7,
        "terrane native: 0,123456,-42,-9223372036854775808\n",
    );

    check_arena_and_mem_programs(&compiler_wasm);
    check_adt_switch_and_std_sha256(&compiler_wasm);
    check_native_fs_syscalls(&compiler_wasm);
    check_native_self_hosted_compiler_frontend(&compiler_wasm);

    // Error handling: missing main & invalid source.
    let no_main = compile_native(
        &compiler_wasm.arm64_macho,
        "emit_native_macho_arm64",
        "(module m (fn helper (params) (eff) (ret i64) (body (ret 1))))",
    );
    assert!(
        no_main.is_err() && no_main.unwrap_err().contains("missing (fn main"),
        "expected missing main diagnostic"
    );
}

fn check_arena_and_mem_programs(compiler_wasm: &TargetCompilers) {
    // 5. Kernel SYS_mmap bump-arena, bytes/buf, overlapping copy_bytes, zero-copy subslice,
    //    first-class string literal expressions, and dynamic io.write_bytes.
    let prog_mem = r#"
(module prog/mem
  (fn echo_len (params (ref s bytes)) (eff io) (ret i64)
    (body
      (do (host io.write_bytes s))
      (ret (len s))))
  (fn main (params) (eff alloc io) (ret i64)
    (body
      (let b (alloc 6))
      (let_mut i 0)
      (while (lt i 6)
        (store b i (mul (add i 1) 10))
        (set i (add i 1)))
      (let sb (subslice_buf b 2 3))
      (store sb 1 99)
      (let sum (add (load b 3) (len sb)))
      (let dst (alloc_bytes 8))
      (store_u8 dst 0 65)
      (store_u8 dst 1 66)
      (store_u8 dst 2 67)
      (store_u8 dst 3 68)
      (store_u8 dst 4 69)
      (store_u8 dst 5 70)
      (copy_bytes dst 2 dst 0 6)
      (do (host io.write_bytes dst))
      (do (host io.write_bytes "|"))
      (let mid (subslice_bytes dst 2 4))
      (do (host io.write_bytes mid))
      (do (host io.write_bytes "|"))
      (let n (call echo_len "hi!"))
      (do (host io.write_bytes "\n"))
      (ret (add sum n)))))
"#;
    // b[3] mutated via subslice_buf -> 99; len(sb)=3 -> sum=102; n=len("hi!")=3 -> 105
    check_program(compiler_wasm, "mem", prog_mem, 105, "ABABCDEF|ABCD|hi!\n");

    // 6. arena_scope bump-pointer reclamation: 50,000 x 1 KiB (> 50 MiB total inside 16 MiB mmap)
    //    and fresh zero-initialization across reused arena memory.
    let prog_scope = r"
(module prog/scope
  (fn main (params) (eff alloc) (ret i64)
    (body
      (let_mut iter 0)
      (let_mut ok 1)
      (while (lt iter 50000)
        (arena_scope
          (let scratch (alloc_bytes 1024))
          (if (ne (load_u8 scratch 0) 0) (then (set ok 0)))
          (store_u8 scratch 0 77)
          (store_u8 scratch 1023 88))
        (set iter (add iter 1)))
      (ret (select (eq ok 1) 50 1)))))
";
    check_program(compiler_wasm, "scope", prog_scope, 50, "");
}

fn check_adt_switch_and_std_sha256(compiler_wasm: &TargetCompilers) {
    // 7. Structs with colliding field names, payload enums + match, and switch with hex consts.
    let prog_adt = r"
(module prog/adt
  (const KEY_HEX i64 0x00_2A)
  (struct Pair (field count i64) (field val i64))
  (struct Rev  (field val i64)   (field count i64))
  (enum Shape (variant Circle i64) (variant Rect i64 i64) (variant Empty))
  (fn area (params (ref s Shape)) (eff) (ret i64)
    (body
      (match s
        (case (Circle r) (ret (mul 3 (mul r r))))
        (case (Rect w h) (ret (mul w h)))
        (case _ (ret 0)))))
  (fn bump_pair (params (mut p Pair)) (eff) (ret unit)
    (body (set_field p count (add (get p count) 10))))
  (fn main (params) (eff alloc) (ret i64)
    (body
      (let p (new Pair 5 100))
      (let r (new Rev 200 7))
      (do (call bump_pair p))
      (let s1 (call area (make Shape Circle 3)))
      (let s2 (call area (make Shape Rect 4 5)))
      (let s3 (call area (make Shape Empty)))
      (let_mut bonus 0)
      (switch (add (get p count) (get r count))
        (case KEY_HEX (set bonus 1))
        (case 22 (set bonus 13))
        (default (set bonus 99)))
      ; p.count=15, r.count=7 -> sum=22 -> bonus=13; s1=27, s2=20, s3=0 -> 27+20+13 = 60
      (ret (add (add s1 s2) (add s3 bonus))))))
";
    check_program(compiler_wasm, "adt", prog_adt, 60, "");

    // 8. Real cross-plate linked Terrane stdlib program (`std/alloc/str_buf` + `std/alloc/sha256`)
    //    compiled directly into a standalone native executable computing FIPS 180-4 SHA-256("abc")!
    let spec_md = r"
# prog/native_sha256
## Permissions
- Only: `alloc, io`
## Dependencies
- `std/alloc` (allow: `alloc`)
## Behavior
### `main() -> int`
- Returns `result == 0`
";
    let mod_src = r#"
(module prog/native_sha256
  (use std/alloc/str_buf as sb)
  (use std/alloc/sha256 as sha)
  (fn main (params) (eff alloc io) (ret i64)
    (body
      (let b (call sb::str_buf_new 16))
      (do (call sb::str_buf_push_bytes b "ab"))
      (do (call sb::str_buf_push_u8 b 99))
      (let msg (call sb::str_buf_finish b))
      (let hex (call sha::sha256_hex msg))
      (do (host io.write_bytes hex))
      (do (host io.write_bytes "\n"))
      (ret 0))))
"#;
    let spec = parse_spec(spec_md).expect("parse native_sha256 spec");
    let module = terrane::wasm::parse_module(mod_src).expect("parse native_sha256 module");
    let linked = terrane::spec::resolve_and_link(&spec, &module, &[repo_root().join("plates")])
        .expect("link std/alloc/str_buf + std/alloc/sha256");
    let linked_src = terrane::ir::format_module(&linked.module);
    check_program(
        compiler_wasm,
        "std_sha256",
        &linked_src,
        0,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
    );
}

fn check_native_fs_syscalls(compiler_wasm: &TargetCompilers) {
    // 9. Direct-kernel POSIX fs.* syscalls (open/write/read/close/unlink) + std/alloc/sha256:
    //    writes "abc" to a temp file, verifies exists -> reads back -> hashes with SHA-256 -> deletes -> verifies gone!
    let tmp_file =
        std::env::temp_dir().join(format!("terrane_native_fs_{}.txt", std::process::id()));
    let _ = fs::remove_file(&tmp_file);
    let tmp_path_str = tmp_file.to_string_lossy().replace('\\', "/");
    let spec_md = r"
# prog/native_fs
## Permissions
- Only: `alloc, io, fs`
## Dependencies
- `std/alloc` (allow: `alloc`)
## Behavior
### `main() -> int`
- Returns `result == 0`
";
    let mod_src = format!(
        r#"
(module prog/native_fs
  (use std/alloc/sha256 as sha)
  (fn main (params) (eff alloc io fs) (ret i64)
    (body
      (let p "{tmp_path_str}")
      (if (host fs.exists p) (then (ret 1)))
      (if (not (host fs.write_bytes p "abc")) (then (ret 2)))
      (if (not (host fs.exists p)) (then (ret 3)))
      (let got (host fs.read_bytes p))
      (let hex (call sha::sha256_hex got))
      (do (host io.write_bytes hex))
      (do (host io.write_bytes "\n"))
      (if (not (host fs.delete p)) (then (ret 4)))
      (if (host fs.exists p) (then (ret 5)))
      (if (ne (len (host fs.read_bytes p)) 0) (then (ret 6)))
      (ret 0))))
"#
    );
    let spec = parse_spec(spec_md).expect("parse native_fs spec");
    let module = terrane::wasm::parse_module(&mod_src).expect("parse native_fs module");
    let linked = terrane::spec::resolve_and_link(&spec, &module, &[repo_root().join("plates")])
        .expect("link std/alloc/sha256 for native_fs");
    let linked_src = terrane::ir::format_module(&linked.module);
    check_program(
        compiler_wasm,
        "native_fs",
        &linked_src,
        0,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
    );
    assert!(
        !tmp_file.exists(),
        "native binary should have unlinked temp file"
    );
}

fn check_native_self_hosted_compiler_frontend(compiler_wasm: &TargetCompilers) {
    // 10. True native self-hosting milestone: compile Terrane's OWN Stage-1A/1B compiler passes
    //     (`compiler/sexpr_lexer` + `compiler/sexpr_parser`) into a standalone native binary that
    //     reads `plates/compiler/.trn/sexpr_lexer.trn` from disk via direct kernel syscalls,
    //     tokenizes & parses its own source natively on bare metal, and matches Wasmtime bit-for-bit!
    let target_file = repo_root().join("plates/compiler/.trn/sexpr_lexer.trn");
    let target_src = fs::read_to_string(&target_file).expect("read sexpr_lexer.trn");
    let wasm_summary = terrane::wasm::parse_sexpr_summary(&target_src)
        .expect("wasm parse_sexpr_summary runtime")
        .expect("wasm parse_sexpr_summary ok");
    let target_path_str = target_file.to_string_lossy().replace('\\', "/");

    let spec_md = r"
# prog/native_frontend
## Permissions
- Only: `alloc, io, fs`
## Dependencies
- `compiler` (allow: `alloc`)
## Behavior
### `main() -> int`
- Returns `result == 0`
";
    let mod_src = format!(
        r#"
(module prog/native_frontend
  (use compiler/sexpr_lexer as lex)
  (use compiler/sexpr_parser as par)
  (fn main (params) (eff alloc io fs) (ret i64)
    (body
      (let src (host fs.read_bytes "{target_path_str}"))
      (let toks (call lex::tokenize src))
      (let ast (call par::parse_tokens toks))
      (if (ne (load ast 0) 0) (then (ret 1)))
      (do (host io.write_bytes "nodes="))
      (do (host io.write_i64 (load ast 1)))
      (do (host io.write_bytes "\n"))
      (ret 0))))
"#
    );
    let spec = parse_spec(spec_md).expect("parse native_frontend spec");
    let module = terrane::wasm::parse_module(&mod_src).expect("parse native_frontend module");
    let linked = terrane::spec::resolve_and_link(&spec, &module, &[repo_root().join("plates")])
        .expect("link compiler/sexpr_lexer + compiler/sexpr_parser");
    let linked_src = terrane::ir::format_module(&linked.module);
    let want_stdout = format!("nodes={}\n", wasm_summary.node_count);
    check_program(
        compiler_wasm,
        "native_frontend",
        &linked_src,
        0,
        &want_stdout,
    );
}

fn host_target_spec(
    compilers: &TargetCompilers,
) -> (&'static str, &'static str, &'static str, &[u8]) {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => (
            "native/arm64_macho/emit",
            "emit_native_macho_arm64",
            "emit_native_macho_arm64",
            &compilers.arm64_macho,
        ),
        ("linux", "aarch64") => (
            "native/arm64_elf/emit",
            "emit_native_elf64_arm64",
            "emit_native_elf64_arm64",
            &compilers.arm64_elf,
        ),
        ("windows", "x86_64") => (
            "native/x86_64_pe/emit",
            "emit_native_pe64_x86_64",
            "emit_native_pe64_x86_64",
            &compilers.x86_64_pe,
        ),
        _ => (
            "native/x86_64_elf/emit",
            "emit_native_elf64_x86_64",
            "emit_native_elf64_x86_64",
            &compilers.x86_64_elf,
        ),
    }
}

fn assert_all_four_targets_compile(compilers: &TargetCompilers, self_src: &str) {
    assert_valid_macho_arm64(
        &compile_native(&compilers.arm64_macho, "emit_native_macho_arm64", self_src)
            .expect("cross-compile arm64_macho"),
    );
    assert_valid_elf64_x86_64(
        &compile_native(&compilers.x86_64_elf, "emit_native_elf64_x86_64", self_src)
            .expect("cross-compile x86_64_elf"),
    );
    assert_valid_elf64_arm64(
        &compile_native(&compilers.arm64_elf, "emit_native_elf64_arm64", self_src)
            .expect("cross-compile arm64_elf"),
    );
    assert_valid_pe64_x86_64(
        &compile_native(&compilers.x86_64_pe, "emit_native_pe64_x86_64", self_src)
            .expect("cross-compile x86_64_pe"),
    );
}

#[test]
fn native_compiler_reaches_bit_exact_stage2_eq_stage3_fixed_point() {
    let compilers = verify_and_emit_native_compiler();
    let dir = std::env::temp_dir().join(format!("terrane_native_fp_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixed-point temp dir");
    let in_path = dir.join("in.trn");
    let out_path = dir.join("out.bin");
    let in_str = in_path.to_string_lossy().replace('\\', "/");
    let out_str = out_path.to_string_lossy().replace('\\', "/");
    let (use_mod, emit_fn, wasm_export, host_wasm) = host_target_spec(&compilers);

    let spec_md = r"
# prog/native_self_host
## Permissions
- Only: `alloc, fs`
## Dependencies
- `native` (allow: `alloc`)
## Behavior
### `main() -> int`
- Returns `result == 0`
";
    let mod_src = format!(
        r#"
(module prog/native_self_host
  (use {use_mod} as emit)
  (fn main (params) (eff alloc fs) (ret i64)
    (body
      (let src (host fs.read_bytes "{in_str}"))
      (let res (call emit::{emit_fn} src))
      (if (or (lt (len res) 2) (ne (load_u8 res 0) 0)) (then (ret 1)))
      (let bin (subslice_bytes res 1 (sub (len res) 1)))
      (if (not (host fs.write_bytes "{out_str}" bin)) (then (ret 2)))
      (ret 0))))
"#
    );
    let spec = parse_spec(spec_md).expect("parse native_self_host spec");
    let module = terrane::wasm::parse_module(&mod_src).expect("parse native_self_host module");
    let linked = terrane::spec::resolve_and_link(&spec, &module, &[repo_root().join("plates")])
        .expect("link entire native compiler");
    let self_src = terrane::ir::format_module(&linked.module);
    fs::write(&in_path, self_src.as_bytes()).expect("write in.trn");

    // Stage 1: compile the entire native compiler itself through Wasmtime -> Stage 1 native binary!
    let stage1 = compile_native(host_wasm, wasm_export, &self_src).unwrap_or_else(|e| {
        panic!(
            "Stage 1 native self-compile failed (src={} B): {e}",
            self_src.len()
        )
    });
    assert_all_four_targets_compile(&compilers, &self_src);

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        let run_stage = |bin: &[u8], name: &str| -> Vec<u8> {
            let exe_name = if cfg!(windows) {
                format!("{name}.exe")
            } else {
                name.to_owned()
            };
            let exe = dir.join(exe_name);
            let _ = fs::remove_file(&out_path);
            fs::write(&exe, bin).expect("write stage exe");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).expect("chmod +x");
            }
            let out = Command::new(&exe)
                .output()
                .unwrap_or_else(|e| panic!("failed executing {name}: {e}"));
            assert_eq!(
                out.status.code(),
                Some(0),
                "{name} exited with {:?} (stderr={})",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            );
            fs::read(&out_path).expect("read stage output binary")
        };

        // Stage 2: run bare-metal Stage 1 native compiler on its own source (ZERO Rust, ZERO Wasmtime!)
        let stage2 = run_stage(&stage1, "terrane_stage1");
        assert_eq!(
            stage1,
            stage2,
            "Stage 1 (Wasm) and Stage 2 (bare-metal native) must match bit-for-bit ({} B vs {} B)",
            stage1.len(),
            stage2.len()
        );

        // Stage 3: run bare-metal Stage 2 native compiler on its own source -> bit-exact fixed point!
        let stage3 = run_stage(&stage2, "terrane_stage2");
        assert_eq!(
            stage2, stage3,
            "Stage 2 and Stage 3 bare-metal native compiler binaries must match bit-for-bit"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_emit_and_build_native_produce_runnable_executables() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let dir = std::env::temp_dir().join(format!("terrane_cli_native_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("demo/.trn")).expect("create demo plate dir");

    // 1. `terrane emit <file> -o <out> --native`
    let trn_file = dir.join("hello.trn");
    let emit_out = exe_path(&dir, "hello_native");
    fs::write(
        &trn_file,
        "(module hello (fn main (params) (eff io) (ret i64) (body (do (host io.write_bytes \"terrane-native-ok\\n\")) (ret 0))))",
    )
    .expect("write hello.trn");
    let emit_res = std::process::Command::new(bin)
        .args(["emit"])
        .arg(&trn_file)
        .args(["-o"])
        .arg(&emit_out)
        .arg("--native")
        .output()
        .expect("run terrane emit --native");
    assert!(
        emit_res.status.success(),
        "terrane emit --native failed: {}",
        String::from_utf8_lossy(&emit_res.stderr)
    );

    // 2. `terrane build <plate> --native -o <out>` (cross-plate linked std/alloc/sha256!)
    fs::write(
        dir.join("demo/_plate.trn.v.md"),
        "# demo\n\n## Permissions\n- Only: `alloc, io`\n\n## Entrypoint\n- `demo/main::main`\n",
    )
    .expect("write _plate.trn.v.md");
    fs::write(
        dir.join("demo/main.trn.v.md"),
        "# demo/main\n\n## Permissions\n- Only: `alloc, io`\n\n## Dependencies\n- `std/alloc` (allow: `alloc`)\n\n## Behavior\n\n### `main() -> int`\n\n- Returns `result == 0`\n",
    )
    .expect("write main.trn.v.md");
    fs::write(
        dir.join("demo/.trn/main.trn"),
        "(module demo/main (fn main (params) (eff alloc io) (ret i64) (body (let hex (call std/alloc/sha256::sha256_hex \"abc\")) (do (host io.write_bytes hex) (host io.write_bytes \"\\n\")) (ret 0))))",
    )
    .expect("write main.trn");
    let build_out = exe_path(&dir, "demo_native");
    let build_res = std::process::Command::new(bin)
        .current_dir(repo_root())
        .args(["build"])
        .arg(dir.join("demo"))
        .args(["--native", "-o"])
        .arg(&build_out)
        .output()
        .expect("run terrane build --native");
    assert!(
        build_res.status.success(),
        "terrane build --native failed: {}",
        String::from_utf8_lossy(&build_res.stderr)
    );

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        let r1 = std::process::Command::new(&emit_out)
            .output()
            .expect("exec hello_native");
        assert_eq!(r1.status.code(), Some(0));
        assert_eq!(String::from_utf8_lossy(&r1.stdout), "terrane-native-ok\n");
        let r2 = std::process::Command::new(&build_out)
            .output()
            .expect("exec demo_native");
        assert_eq!(r2.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&r2.stdout),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn native_cli_syscalls_and_argv_router_execute_bare_metal() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let dir = std::env::temp_dir().join(format!("terrane_native_cli_sys_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");

    // 1. Direct-kernel io.args, io.read_stdin, io.write_err, and fs.mkdir via `terrane emit --native`
    let sub_dir = dir.join("nested_mk");
    let sub_file = sub_dir.join("ok.txt");
    let sub_dir_s = sub_dir.to_string_lossy().replace('\\', "/");
    let sub_file_s = sub_file.to_string_lossy().replace('\\', "/");
    let sys_src = format!(
        r#"(module cli_sys
  (fn main (params) (eff alloc io fs) (ret i64)
    (body
      (let a (host io.args))
      (let selfp (host fs.self_exe))
      (let sin (host io.read_stdin))
      (let mk1 (host fs.mkdir "{sub_dir_s}"))
      (let mk2 (host fs.mkdir "{sub_dir_s}"))
      (let wr (host fs.write_bytes "{sub_file_s}" sin))
      (let ex (host fs.exists "{sub_file_s}"))
      (let self_ok (and (gt (len selfp) 0) (host fs.exists selfp)))
      (do (host io.write_i64 (len a)) (host io.write_bytes ":") (host io.write_bytes a) (host io.write_bytes "|") (host io.write_bytes sin) (host io.write_err "err-ok\n"))
      (if (and mk1 mk2 wr ex self_ok) (then (ret 0)) (else (ret 9))))))"#
    );
    let sys_trn = dir.join("cli_sys.trn");
    let sys_bin = exe_path(&dir, "cli_sys_bin");
    fs::write(&sys_trn, &sys_src).expect("write cli_sys.trn");
    let emit_sys = std::process::Command::new(bin)
        .args(["emit"])
        .arg(&sys_trn)
        .args(["-o"])
        .arg(&sys_bin)
        .arg("--native")
        .output()
        .expect("terrane emit --native cli_sys");
    assert!(
        emit_sys.status.success(),
        "terrane emit --native cli_sys failed: {}",
        String::from_utf8_lossy(&emit_sys.stderr)
    );

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        use std::io::Write;
        let mut child = std::process::Command::new(&sys_bin)
            .args(["alpha", "beta", "gamma"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn cli_sys_bin");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(b"piped-hello")
            .expect("write stdin");
        let out = child.wait_with_output().expect("wait cli_sys_bin");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stdout, b"16:alpha\0beta\0gamma|piped-hello");
        assert_eq!(out.stderr, b"err-ok\n");
        assert_eq!(fs::read(&sub_file).expect("read ok.txt"), b"piped-hello");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn native_cli_argv_router_executes_bare_metal() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let dir = std::env::temp_dir().join(format!("terrane_native_router_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");

    let router_spec = terrane::spec::parse_spec(
        "# native_router\n\n## Permissions\n- Only: `alloc, io`\n\n## Dependencies\n- `cli/argv` (allow: `alloc`)\n\n## Behavior\n\n### `main() -> int`\n\n- Returns `result >= 0`\n",
    )
    .expect("parse router spec");
    let router_src = r#"(module native_router
  (fn main (params) (eff alloc io) (ret i64)
    (body
      (let argv (host io.args))
      (let res (call cli/argv/router::parse_argv argv "0.2.0"))
      (if (eq (len res) 0) (then (ret 99)))
      (let st (load_u8 res 0))
      (if (eq st 1)
        (then
          (let msg (subslice_bytes res 1 (sub (len res) 1)))
          (do (host io.write_bytes msg))
          (ret 0)))
      (if (eq st 2)
        (then
          (let msg (subslice_bytes res 1 (sub (len res) 1)))
          (do (host io.write_err msg))
          (ret 2)))
      (let cmd (load_u8 res 1))
      (do (host io.write_bytes "cmd=") (host io.write_i64 cmd) (host io.write_bytes "\n"))
      (ret 0))))"#;
    let router_mod = terrane::wasm::parse_module(router_src).expect("parse native_router");
    let linked_router =
        terrane::spec::resolve_and_link(&router_spec, &router_mod, &[repo_root().join("plates")])
            .expect("link cli/argv/router");
    let router_trn = dir.join("native_router.trn");
    let router_bin = exe_path(&dir, "native_router_bin");
    fs::write(
        &router_trn,
        terrane::ir::format_module(&linked_router.module),
    )
    .expect("write native_router.trn");
    let emit_router = std::process::Command::new(bin)
        .args(["emit"])
        .arg(&router_trn)
        .args(["-o"])
        .arg(&router_bin)
        .arg("--native")
        .output()
        .expect("terrane emit --native native_router");
    assert!(
        emit_router.status.success(),
        "terrane emit --native native_router failed: {}",
        String::from_utf8_lossy(&emit_router.stderr)
    );

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        let r_ver = std::process::Command::new(&router_bin)
            .arg("--version")
            .output()
            .expect("exec native_router --version");
        assert_eq!(r_ver.status.code(), Some(0));
        assert_eq!(String::from_utf8_lossy(&r_ver.stdout), "terrane 0.2.0\n");

        let r_cmd = std::process::Command::new(&router_bin)
            .args(["build", "greeter", "--native"])
            .output()
            .expect("exec native_router build");
        assert_eq!(
            r_cmd.status.code(),
            Some(0),
            "native_router build stderr={}",
            String::from_utf8_lossy(&r_cmd.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&r_cmd.stdout), "cmd=5\n");

        let r_err = std::process::Command::new(&router_bin)
            .args(["check", "a.trn", "--native"])
            .output()
            .expect("exec native_router bad flag");
        assert_eq!(r_err.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&r_err.stderr).contains("--native"),
            "expected --native error on stderr, got: {}",
            String::from_utf8_lossy(&r_err.stderr)
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn native_smt_z3_proves_and_refutes_real_terrane_contracts_bare_metal() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let dir = std::env::temp_dir().join(format!("terrane_native_z3_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");

    // Link Terrane's REAL self-hosted `sexpr_lexer` + `sexpr_parser` + `smt_vcgen` into a
    // standalone bare-metal native binary that invokes OS `z3` via `(host smt.z3 ...)`!
    let prover_spec = terrane::spec::parse_spec(
        "# native_prover\n\n## Permissions\n- Only: `alloc, io, fs, smt`\n\n## Dependencies\n- `compiler` (allow: `alloc`)\n\n## Behavior\n\n### `main() -> int`\n\n- Returns `result >= 0`\n",
    )
    .expect("parse prover spec");
    let prover_src = "(module native_prover
  (fn main (params) (eff alloc io fs smt) (ret i64)
    (body
      (let path (host io.args))
      (let src (host fs.read_bytes path))
      (let toks (call compiler/sexpr_lexer::tokenize src))
      (let ast (call compiler/sexpr_parser::parse_tokens toks))
      (let smt (call compiler/smt_vcgen::generate_vcs_mode src ast 0))
      (let out (host smt.z3 smt))
      (do (host io.write_bytes out))
      (if (and (ge (len out) 5) (eq (load_u8 out 0) 117) (eq (load_u8 out 1) 110) (eq (load_u8 out 2) 115) (eq (load_u8 out 3) 97) (eq (load_u8 out 4) 116))
        (then (ret 0))
        (else (ret 1))))))";
    let prover_mod = terrane::wasm::parse_module(prover_src).expect("parse native_prover");
    let linked =
        terrane::spec::resolve_and_link(&prover_spec, &prover_mod, &[repo_root().join("plates")])
            .expect("link compiler/{sexpr_lexer,sexpr_parser,smt_vcgen}");
    let prover_trn = dir.join("native_prover.trn");
    let prover_bin = exe_path(&dir, "native_prover_bin");
    fs::write(&prover_trn, terrane::ir::format_module(&linked.module))
        .expect("write native_prover.trn");

    let emit = std::process::Command::new(bin)
        .args(["emit"])
        .arg(&prover_trn)
        .args(["-o"])
        .arg(&prover_bin)
        .arg("--native")
        .output()
        .expect("terrane emit --native native_prover");
    assert!(
        emit.status.success(),
        "terrane emit --native native_prover failed: {}",
        String::from_utf8_lossy(&emit.stderr)
    );

    let good_trn = dir.join("good.trn");
    fs::write(
        &good_trn,
        "(module good (fn inc_pos (params (val x i64)) (eff) (req (ge x 0)) (ens (gt result x)) (ret i64) (body (ret (add x 1)))))",
    )
    .expect("write good.trn");
    let bad_trn = dir.join("bad.trn");
    fs::write(
        &bad_trn,
        "(module bad (fn broken (params (val x i64)) (eff) (req (ge x 0)) (ens (gt result x)) (ret i64) (body (ret (sub x 1)))))",
    )
    .expect("write bad.trn");

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        let r_good = std::process::Command::new(&prover_bin)
            .arg(&good_trn)
            .output()
            .expect("exec native_prover good.trn");
        assert_eq!(
            r_good.status.code(),
            Some(0),
            "good.trn stdout={}",
            String::from_utf8_lossy(&r_good.stdout)
        );
        assert!(
            String::from_utf8_lossy(&r_good.stdout).starts_with("unsat"),
            "expected unsat, got: {}",
            String::from_utf8_lossy(&r_good.stdout)
        );

        let r_bad = std::process::Command::new(&prover_bin)
            .arg(&bad_trn)
            .output()
            .expect("exec native_prover bad.trn");
        assert_eq!(
            r_bad.status.code(),
            Some(1),
            "bad.trn stdout={}",
            String::from_utf8_lossy(&r_bad.stdout)
        );
        assert!(
            String::from_utf8_lossy(&r_bad.stdout).starts_with("sat"),
            "expected sat counterexample, got: {}",
            String::from_utf8_lossy(&r_bad.stdout)
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

const TOOL_BINARIES: [(&str, &str); 5] = [
    ("tools/terrane", "terrane"),
    ("tools/terrane_verify", "terrane-verify"),
    ("tools/terrane_build", "terrane-build"),
    ("tools/terrane_net", "terrane-net"),
    ("tools/terrane_mcp", "terrane-mcp"),
];

fn assert_quad_target_native_cli(root: &std::path::Path) {
    for plate_name in ["tools/terrane", "tools/terrane_build"] {
        let built_plate = terrane::spec::build_executable_plate_with_mode(
            plate_name,
            &root.join("plates"),
            &[root.join("plates")],
            None,
            false,
        )
        .unwrap_or_else(|e| panic!("link {plate_name} plate: {e}"));
        let linked_src = terrane::ir::format_module(&built_plate.module);
        for (export, check) in [
            (
                "emit_native_macho_arm64",
                assert_valid_macho_arm64 as fn(&[u8]),
            ),
            (
                "emit_native_elf64_x86_64",
                assert_valid_elf64_x86_64 as fn(&[u8]),
            ),
            (
                "emit_native_elf64_arm64",
                assert_valid_elf64_arm64 as fn(&[u8]),
            ),
            (
                "emit_native_pe64_x86_64",
                assert_valid_pe64_x86_64 as fn(&[u8]),
            ),
        ] {
            let raw = terrane::wasm::call_cli_bytes(
                export,
                &[terrane::wasm::WasmArg::Bytes(linked_src.as_bytes())],
                4_000_000_000,
            )
            .unwrap_or_else(|e| panic!("cli.wasm::{export} ({plate_name}) failed: {e}"));
            assert_eq!(
                raw.first().copied(),
                Some(0),
                "{export} ({plate_name}) error: {}",
                String::from_utf8_lossy(&raw[1..])
            );
            check(&raw[1..]);
        }
    }
}

fn build_stage1_tool_binaries(
    bin: &str,
    root: &std::path::Path,
    stage1_dir: &std::path::Path,
) -> std::path::PathBuf {
    for (plate, stem) in TOOL_BINARIES {
        let out_bin = exe_path(stage1_dir, stem);
        let plate_arg = format!("plates/{plate}");
        let build = std::process::Command::new(bin)
            .current_dir(root)
            .args(["build", &plate_arg, "--native", "-o"])
            .arg(&out_bin)
            .output()
            .unwrap_or_else(|e| panic!("terrane build {plate_arg} --native: {e}"));
        assert!(
            build.status.success(),
            "building {stem} ({plate_arg}) failed: {}",
            String::from_utf8_lossy(&build.stderr)
        );
    }
    let router = exe_path(stage1_dir, "terrane");
    let router_bytes = fs::read(&router).expect("read thin terrane router");
    assert!(
        router_bytes.len() < 128 * 1024,
        "thin terrane router should stay tiny (<128 KiB), got {} B",
        router_bytes.len()
    );
    router
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_lint_plates_parity(stage0_bin: &str, native_bin: &std::path::Path) {
    let native_out = std::process::Command::new(native_bin)
        .current_dir(repo_root())
        .args(["lint", "plates"])
        .output()
        .expect("native lint plates");
    let stage0_out = std::process::Command::new(stage0_bin)
        .current_dir(repo_root())
        .args(["lint", "plates"])
        .output()
        .expect("stage0 lint plates");
    assert!(native_out.status.success() && stage0_out.status.success());
    let native_s = String::from_utf8_lossy(&native_out.stdout);
    let stage0_s = String::from_utf8_lossy(&stage0_out.stdout);
    assert!(
        native_s.contains("spec(s)") && stage0_s.trim().starts_with(native_s.trim()),
        "native lint plates ({native_s:?}) must match stage0 count ({stage0_s:?})"
    );
}

#[test]
fn standalone_zero_rust_native_terrane_cli_executes_full_toolchain() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let root = repo_root();
    let dir = std::env::temp_dir().join(format!("terrane_tools_cli_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let stage1_dir = dir.join("s1");
    fs::create_dir_all(&stage1_dir).expect("create temp s1 dir");
    assert_quad_target_native_cli(&root);
    let native_cli = build_stage1_tool_binaries(bin, &root, &stage1_dir);

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    {
        let run_cli = |args: &[&str]| {
            std::process::Command::new(&native_cli)
                .current_dir(&root)
                .args(args)
                .output()
                .expect("run thin terrane router")
        };

        let ver = run_cli(&["--version"]);
        assert_eq!(ver.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&ver.stdout),
            concat!("terrane ", env!("CARGO_PKG_VERSION"), "\n")
        );

        let upg = run_cli(&["upgrade", "--check", "--version", "0.6.0", "--json"]);
        assert_eq!(upg.status.code(), Some(0));
        let upg_s = String::from_utf8_lossy(&upg.stdout);
        assert!(
            upg_s.contains("\"ok\":true") && upg_s.contains("\"action\":\"check\""),
            "upgrade stdout={upg_s}"
        );

        let lint = run_cli(&["lint", "plates/std/core/fmt.trn.v.md"]);
        assert_eq!(lint.status.code(), Some(0));

        assert_lint_plates_parity(bin, &native_cli);

        let vfy = run_cli(&["verify", "plates/std/core/fmt.trn.v.md"]);
        assert_eq!(vfy.status.code(), Some(0));
        assert!(
            String::from_utf8_lossy(&vfy.stdout)
                .contains("77/77 proofs, 10 scenarios, 1061 B wasm"),
            "verify stdout={}",
            String::from_utf8_lossy(&vfy.stdout)
        );

        let chk = run_cli(&["check", "plates/std/core/.trn/fmt.trn"]);
        assert_eq!(chk.status.code(), Some(0));
        assert!(String::from_utf8_lossy(&chk.stdout).contains("0 errors"));

        let prv = run_cli(&["prove", "plates/std/core/.trn/fmt.trn"]);
        assert_eq!(prv.status.code(), Some(0));
        assert!(
            String::from_utf8_lossy(&prv.stdout).contains("43/43 proved"),
            "prove stdout={}",
            String::from_utf8_lossy(&prv.stdout)
        );

        let wasm_out = dir.join("fmt.wasm");
        let wasm_s = wasm_out.to_string_lossy().to_string();
        let emw = run_cli(&["emit", "plates/std/core/.trn/fmt.trn", "-o", &wasm_s]);
        assert_eq!(emw.status.code(), Some(0));
        let wasm_bytes = fs::read(&wasm_out).expect("read emitted wasm");
        wasmparser::Validator::new()
            .validate_all(&wasm_bytes)
            .expect("zero-Rust terrane-native emitted valid WebAssembly");

        let hi_trn = dir.join("hi.trn");
        let hi_bin = exe_path(&dir, "hi_bin");
        fs::write(
            &hi_trn,
            "(module hi (fn main (params) (eff io) (ret i64) (body (do (host io.write_bytes \"hello-from-zero-rust-terrane\\n\")) (ret 0))))",
        )
        .expect("write hi.trn");
        let emn = run_cli(&[
            "emit",
            &hi_trn.to_string_lossy(),
            "-o",
            &hi_bin.to_string_lossy(),
            "--native",
        ]);
        assert_eq!(emn.status.code(), Some(0));
        // Directly executable without external chmod (terrane-native calls direct-kernel fs.chmod_exec)!
        let hi_run = std::process::Command::new(&hi_bin)
            .output()
            .expect("exec hi_bin");
        assert_eq!(hi_run.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&hi_run.stdout),
            "hello-from-zero-rust-terrane\n"
        );

        assert_native_mcp_stdio(&native_cli, &root);
        assert_native_plate_build_and_self_rebuild(&native_cli, &root, &dir);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn rebuild_and_assert_stage2_tools(
    native_cli: &std::path::Path,
    root: &std::path::Path,
    stage2_dir: &std::path::Path,
) -> std::path::PathBuf {
    let stage1_dir = native_cli.parent().expect("s1 dir");
    fs::create_dir_all(stage2_dir).expect("create s2 dir");
    for (plate, stem) in TOOL_BINARIES {
        let s1_bin = exe_path(stage1_dir, stem);
        let s2_bin = exe_path(stage2_dir, stem);
        let plate_arg = format!("plates/{plate}");
        let s2 = std::process::Command::new(native_cli)
            .current_dir(root)
            .args(["build", &plate_arg, "--native", "-o"])
            .arg(&s2_bin)
            .output()
            .unwrap_or_else(|e| panic!("Stage 1 rebuild of {plate_arg}: {e}"));
        assert_eq!(
            s2.status.code(),
            Some(0),
            "Stage 1 self-rebuild of {stem} stderr={}",
            String::from_utf8_lossy(&s2.stderr)
        );
        let b1 = fs::read(&s1_bin).expect("read stage1");
        let b2 = fs::read(&s2_bin).expect("read stage2");
        assert_eq!(
            b1,
            b2,
            "zero-Rust Stage 1 ({} B) and Stage 2 ({} B) {stem} binaries must be bit-for-bit identical",
            b1.len(),
            b2.len()
        );
    }
    exe_path(stage2_dir, "terrane")
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_plate_build_and_self_rebuild(
    native_cli: &std::path::Path,
    root: &std::path::Path,
    dir: &std::path::Path,
) {
    let greeter_bin = exe_path(dir, "greeter_from_native");
    let gb = std::process::Command::new(native_cli)
        .current_dir(root)
        .args(["build", "plates/greeter", "--native", "-o"])
        .arg(&greeter_bin)
        .output()
        .expect("terrane-native build plates/greeter --native");
    assert_eq!(
        gb.status.code(),
        Some(0),
        "greeter build stderr={}",
        String::from_utf8_lossy(&gb.stderr)
    );
    let gr = std::process::Command::new(&greeter_bin)
        .output()
        .expect("exec greeter_from_native");
    assert_eq!(gr.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&gr.stdout), "Hello, Terrane!\n");

    let stage2_cli = rebuild_and_assert_stage2_tools(native_cli, root, &dir.join("s2"));
    // Stage 2 bare-metal binary verifies multi-file + cross-plate directory `plates/greeter`
    // and all 8 `plates/std/core` specs recursively using direct-kernel Z3 + Wasm emit!
    let s2_vdir = std::process::Command::new(&stage2_cli)
        .current_dir(root)
        .args(["verify", "plates/std/core"])
        .output()
        .expect("exec stage2 verify plates/std/core");
    assert_eq!(
        s2_vdir.status.code(),
        Some(0),
        "stage2 verify std/core stderr={}",
        String::from_utf8_lossy(&s2_vdir.stderr)
    );
    assert!(
        String::from_utf8_lossy(&s2_vdir.stdout).contains("verify dir ok: 8/8 spec(s) passed"),
        "stdout={}",
        String::from_utf8_lossy(&s2_vdir.stdout)
    );

    // Stage 2 bare-metal tools parity: wit, openapi, plate inspect/verify, std list, doc, init + verify!
    let run_s2 = |args: &[&str]| {
        let out = std::process::Command::new(&stage2_cli)
            .current_dir(root)
            .args(args)
            .output()
            .expect("exec stage2 tool");
        assert_eq!(
            out.status.code(),
            Some(0),
            "stage2 {args:?} failed: stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(run_s2(&["wit", "plates/greeter/main.trn.v.md"]).contains("world main {"));
    assert!(
        run_s2(&["openapi", "plates/orders_api/api.trn.v.md"]).contains("\"openapi\":\"3.1.0\"")
    );
    let pi = run_s2(&["plate", "inspect", "greeter"]);
    assert!(pi.contains("plate: greeter") && pi.contains("entrypoint: greeter/main::main"));
    assert!(run_s2(&["plate", "verify", "greeter"]).contains("verify dir ok: 1/1 spec(s) passed"));
    let sl = run_s2(&["std", "list", "fmt"]);
    assert!(sl.contains("std/core/fmt [pure]"), "std list stdout={sl}");
    let docs_dir = dir.join("s2_docs");
    let doc_out = run_s2(&["doc", "plates/greeter", "--out", docs_dir.to_str().unwrap()]);
    assert!(doc_out.contains("doc ok:") && docs_dir.join("modules/greeter__main.html").is_file());
    let init_dir = dir.join("nested/hello_app");
    assert!(
        run_s2(&["init", init_dir.to_str().unwrap()]).contains("Initialized Terrane 'hello_app'")
    );
    let iv = run_s2(&["verify", init_dir.join("main.trn.v.md").to_str().unwrap()]);
    assert!(iv.contains("4/4 proofs"), "init verify stdout={iv}");

    assert_native_stage2_bootstrap_test_graph(&stage2_cli, root);
    assert_native_policy_caps_and_complexity(&stage2_cli, root);
    assert_native_component_emit_and_compose(&stage2_cli, root);
    #[cfg(unix)]
    assert_native_oci_push_and_pull(&stage2_cli, root);
    assert_native_serve_orders_api(&stage2_cli, root);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_stage2_bootstrap_test_graph(
    self_rebuilt: &std::path::Path,
    root: &std::path::Path,
) {
    let run_s2 = |args: &[&str]| -> String {
        let out = std::process::Command::new(self_rebuilt)
            .args(args)
            .current_dir(root)
            .output()
            .expect("exec stage2");
        assert!(
            out.status.success(),
            "stage2 {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let bs = run_s2(&["bootstrap", "--check"]);
    assert!(
        bs.contains("bootstrap check ok: all 12 passes match embedded seeds bit-for-bit")
            && bs.contains("cli.wasm="),
        "bootstrap stdout={bs}"
    );
    // Stage 2 bare-metal `run` compiles and executes `plates/greeter` with forwarded CLI args via `fs.exec_args`!
    assert_eq!(run_s2(&["run", "plates/greeter"]), "Hello, Terrane!\n");
    assert_eq!(
        run_s2(&["run", "plates/greeter", "--", "World"]),
        "Hello, World!\n"
    );
    let tall = run_s2(&["test", "plates"]);
    for needle in [
        "core_suite.trn.v.md (native_tests=1, proofs=40/40)",
        "cross_plate_invariants_suite.trn.v.md (native_tests=3, proofs=71/71)",
        "reject_broken_internal_invariant.trn.v.md (native_tests=0, proofs=2/3)",
        "htmx_suite.trn.v.md (native_tests=2, proofs=36/36)",
        "optimizer_suite.trn.v.md (native_tests=9, proofs=89/89)",
        "reject_bad_route.trn.v.md",
        "api_suite.trn.v.md (native_tests=0, proofs=10/10)",
        "test ok: 23/23 test suite(s) passed",
    ] {
        assert!(tall.contains(needle), "missing '{needle}' in stdout={tall}");
    }
    let vord = run_s2(&["verify", "plates/orders_api/api.trn.v.md"]);
    assert!(vord.contains("48/48 proofs"), "orders_api verify={vord}");
    // Verify a failing zero-arg `-> bool` test is genuinely caught by bare-metal native execution.
    let bad_dir =
        std::env::temp_dir().join(format!("terrane_native_fail_test_{}", std::process::id()));
    fs::create_dir_all(bad_dir.join("tests/.trn")).expect("mkdir bad tests");
    fs::write(
        bad_dir.join("tests/bad_suite.trn.v.md"),
        "# bad_suite\n\n## Permissions\n- Only: `alloc`\n\n## Tests\n\n### `test_fail() -> bool`\n",
    )
    .expect("write bad spec");
    fs::write(
        bad_dir.join("tests/.trn/bad_suite.trn"),
        "(module bad_suite (fn test_fail (params) (eff alloc) (ret bool) (body (ret false))))\n",
    )
    .expect("write bad trn");
    let bad_out = std::process::Command::new(self_rebuilt)
        .args(["test", bad_dir.to_str().unwrap()])
        .current_dir(root)
        .output()
        .expect("exec failing test");
    let _ = fs::remove_dir_all(&bad_dir);
    assert!(
        !bad_out.status.success()
            && String::from_utf8_lossy(&bad_out.stderr).contains("FAIL: test_fail"),
        "expected native failing test rejection, got status={:?} stderr={}",
        bad_out.status.code(),
        String::from_utf8_lossy(&bad_out.stderr)
    );
    let fmt_src = fs::read_to_string(root.join("plates/std/core/.trn/fmt.trn")).unwrap();
    let expected_root =
        terrane::ir::GraphStore::from_module(&terrane::wasm::parse_module(&fmt_src).unwrap())
            .snapshot()
            .root_hash
            .0;
    let gr = run_s2(&["graph", "plates/std/core/.trn/fmt.trn"]);
    assert!(
        gr.contains(&format!("root   blake3:{expected_root}"))
            && gr.contains("i64_decimal_len")
            && gr.contains("write_u64"),
        "graph stdout={gr}"
    );
    let cl = run_s2(&[
        "lint",
        "tests/conformance/verifiedmark/valid",
        "--profile",
        "core",
    ]);
    assert!(cl.contains("lint ok:"), "core lint stdout={cl}");
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_mcp_stdio(native_cli: &std::path::Path, root: &std::path::Path) {
    use std::io::Write;
    let mcp_req = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_prove_fn\",\"arguments\":{\"path\":\"plates/std/core/.trn/fmt.trn\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_verify_file\",\"arguments\":{\"spec_path\":\"plates/greeter/main.trn.v.md\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_std_catalog\",\"arguments\":{\"filter\":\"fmt\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_graph_put\",\"arguments\":{\"source\":\"(module demo (fn inc (params (val x i64)) (eff) (req (ge x 0)) (ens (gt result x)) (ret i64) (body (ret (add x 1)))))\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_graph_put\",\"arguments\":{\"source\":\"(fn dbl (params (val x i64)) (eff) (ret i64) (body (ret (add x x))))\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_graph_snapshot\",\"arguments\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_check\",\"arguments\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_prove\",\"arguments\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_verify_spec\",\"arguments\":{\"spec\":\"# demo\\n\\n## Permissions\\n- Only: `pure`\\n\\n## Behavior\\n\\n### `inc(x: int) -> int`\\n- Given `x >= 0`\\n- Returns `result > x`\\n\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_run\",\"arguments\":{\"function\":\"inc\",\"args\":[41]}}}\n"
    );
    let mut mcp = std::process::Command::new(native_cli)
        .current_dir(root)
        .arg("mcp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn terrane-native mcp");
    mcp.stdin
        .take()
        .expect("mcp stdin")
        .write_all(mcp_req.as_bytes())
        .expect("write mcp");
    let mcp_out = mcp.wait_with_output().expect("wait terrane-native mcp");
    assert_eq!(mcp_out.status.code(), Some(0));
    let mcp_lines: Vec<&str> = std::str::from_utf8(&mcp_out.stdout)
        .expect("utf8 mcp stdout")
        .lines()
        .collect();
    assert_eq!(
        mcp_lines.len(),
        12,
        "expected 12 JSON-RPC responses: {mcp_lines:?}"
    );
    assert!(mcp_lines[0].contains("\"terrane-oracle\""));
    assert!(mcp_lines[1].contains("\"terrane_prove_fn\""));
    assert!(mcp_lines[2].contains("\\\"proved\\\":43,\\\"total\\\":43"));
    assert!(
        mcp_lines[3].contains("\\\"ok\\\":true") && mcp_lines[3].contains("\\\"wasm_bytes\\\":")
    );
    assert!(mcp_lines[4].contains("std/core/fmt") && mcp_lines[4].contains("pure"));
    assert!(
        mcp_lines[5].contains("\\\"module\\\":\\\"demo\\\"")
            && mcp_lines[5].contains("\\\"inc\\\"")
    );
    assert!(mcp_lines[6].contains("\\\"dbl\\\""));
    assert!(
        mcp_lines[7].contains("\\\"root_hash\\\":") && mcp_lines[7].contains("\\\"nodes\\\":[")
    );
    assert!(mcp_lines[8].contains("\\\"ok\\\":true,\\\"functions\\\":2"));
    assert!(
        mcp_lines[9].contains("\\\"all_proved\\\":true")
            && mcp_lines[9].contains("\\\"proved\\\":1")
    );
    assert!(
        mcp_lines[10].contains("\\\"passed\\\":true")
            && mcp_lines[10].contains("\\\"obligations_proved\\\":1")
    );
    assert!(
        mcp_lines[11].contains("\\\"return_value\\\":\\\"42\\\"")
            && mcp_lines[11].contains("\\\"exit_code\\\":0")
    );
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_policy_caps_and_complexity(native_cli: &std::path::Path, root: &std::path::Path) {
    let tmp = std::env::temp_dir().join(format!("terrane_native_policy_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join(".trn")).expect("mkdir policy test");
    fs::write(
        tmp.join("_plate.trn.v.md"),
        "# ptest\n\n## Permissions\n- Only: `pure`\n",
    )
    .expect("write plate");
    let run_v = |spec: &str, trn: &str| {
        fs::write(tmp.join("m.trn.v.md"), spec).expect("write spec");
        fs::write(tmp.join(".trn/m.trn"), trn).expect("write trn");
        std::process::Command::new(native_cli)
            .current_dir(root)
            .args(["verify", &tmp.join("m.trn.v.md").display().to_string()])
            .output()
            .expect("run terrane-native verify")
            .status
            .code()
    };
    let ok_spec =
        "# ptest/m\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `f(x: int) -> int`\n";
    let ok_trn = "(module ptest/m (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))\n";
    assert_eq!(
        run_v(ok_spec, ok_trn),
        Some(0),
        "baseline pure module must pass"
    );
    // 1. Ancestor policy widening (`Only: alloc` under `Only: pure` parent) must be rejected.
    let wide_spec =
        "# ptest/m\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `f(x: int) -> int`\n";
    assert_ne!(
        run_v(wide_spec, ok_trn),
        Some(0),
        "policy widening must fail"
    );
    // 2. Forbidden capability (`alloc` used in `Only: pure` spec) must be rejected.
    let cap_trn = "(module ptest/m (fn f (params (val x i64)) (eff alloc) (ret i64) (body (let _b (alloc_bytes 4)) (ret x))))\n";
    assert_ne!(
        run_v(ok_spec, cap_trn),
        Some(0),
        "forbidden capability must fail"
    );
    // 3. Structural complexity violation (`E0401`: 9 params > default 8) must be rejected.
    let cpx_spec = "# ptest/m\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `f(a: int, b: int, c: int, d: int, e: int, g: int, h: int, i: int, j: int) -> int`\n";
    let cpx_trn = "(module ptest/m (fn f (params (val a i64) (val b i64) (val c i64) (val d i64) (val e i64) (val g i64) (val h i64) (val i i64) (val j i64)) (eff) (ret i64) (body (ret a))))\n";
    assert_ne!(
        run_v(cpx_spec, cpx_trn),
        Some(0),
        "E0401 complexity violation must fail"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_component_emit_and_compose(native_cli: &std::path::Path, root: &std::path::Path) {
    let tmp = std::env::temp_dir().join(format!("terrane_native_comp_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).expect("mkdir comp test");
    let g_out = tmp.join("greeter.comp.wasm");
    let f_out = tmp.join("fmt.comp.wasm");
    let c_out = tmp.join("composed.comp.wasm");
    let run_ok = |args: &[&str]| {
        let out = std::process::Command::new(native_cli)
            .current_dir(root)
            .args(args)
            .output()
            .expect("run terrane-native");
        assert!(
            out.status.success(),
            "args={args:?} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let g_s = g_out.display().to_string();
    let f_s = f_out.display().to_string();
    let c_s = c_out.display().to_string();
    let dep = format!("fmt={f_s}");
    assert!(
        run_ok(&["build", "plates/greeter", "--component", "-o", &g_s])
            .contains("component emit ok:")
    );
    assert!(
        run_ok(&[
            "emit",
            "plates/std/core/.trn/fmt.trn",
            "--component",
            "-o",
            &f_s
        ])
        .contains("component emit ok:")
    );
    assert!(
        run_ok(&["plate", "compose", &g_s, "--dep", &dep, "--out", &c_s]).contains("compose ok:")
    );

    let g_bytes = fs::read(&g_out).expect("read greeter comp");
    let f_bytes = fs::read(&f_out).expect("read fmt comp");
    let c_bytes = fs::read(&c_out).expect("read composed comp");
    assert!(terrane::wasm::is_wasm_component(&g_bytes));
    assert!(terrane::wasm::is_wasm_component(&f_bytes));
    assert!(terrane::wasm::is_wasm_component(&c_bytes));

    let res = terrane::wasm::run_component_typed(
        &c_bytes,
        "main",
        &[terrane::wasm::TypedVal::Bytes(b"Terrane".to_vec())],
        &terrane::wasm::RunConfig::default(),
    )
    .expect("execute composed component");
    assert_eq!(res.stdout, "Hello, Terrane!\n");
    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64")
))]
#[allow(clippy::too_many_lines)]
fn assert_native_oci_push_and_pull(native_cli: &std::path::Path, root: &std::path::Path) {
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind native OCI mock");
    let addr = listener.local_addr().expect("oci mock addr");
    listener.set_nonblocking(true).expect("nonblocking");
    let blobs = Arc::new(Mutex::new(BTreeMap::<String, Vec<u8>>::new()));
    let manifests = Arc::new(Mutex::new(BTreeMap::<String, Vec<u8>>::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let (b_srv, m_srv, s_srv) = (
        Arc::clone(&blobs),
        Arc::clone(&manifests),
        Arc::clone(&stop),
    );
    let srv = std::thread::spawn(move || {
        while !s_srv.load(Ordering::Relaxed) {
            let Ok((mut st, _)) = listener.accept() else {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            };
            let _ = st.set_nonblocking(false);
            let (mut buf, mut chunk) = (Vec::new(), [0u8; 4096]);
            let Some(sep) = (loop {
                match st.read(&mut chunk) {
                    Ok(0) | Err(_) => break None,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break Some(p);
                        }
                    }
                }
            }) else {
                continue;
            };
            let head = String::from_utf8_lossy(&buf[..sep]).into_owned();
            let mut lines = head.lines();
            let mut rl = lines.next().unwrap_or("").split_whitespace();
            let (method, path) = (rl.next().unwrap_or(""), rl.next().unwrap_or(""));
            let mut clen = 0usize;
            let mut auth = String::new();
            for l in lines {
                if let Some((k, v)) = l.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        clen = v.trim().parse().unwrap_or(0);
                    } else if k.eq_ignore_ascii_case("authorization") {
                        v.trim().clone_into(&mut auth);
                    }
                }
            }
            let mut body = buf[sep + 4..].to_vec();
            while body.len() < clen {
                let Ok(n) = st.read(&mut chunk) else { break };
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
            }
            body.truncate(clen);
            let send = |st: &mut std::net::TcpStream, code: u16, extra: &str, data: &[u8]| {
                let h = format!(
                    "HTTP/1.1 {code} OK\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
                    data.len()
                );
                let _ = st.write_all(h.as_bytes());
                if method != "HEAD" {
                    let _ = st.write_all(data);
                }
                let _ = st.flush();
            };
            if path.starts_with("/token") {
                send(&mut st, 200, "", b"{\"token\":\"native-test-tok\"}");
            } else if auth != "Bearer native-test-tok" {
                let wa = format!(
                    "WWW-Authenticate: Bearer realm=\"http://{addr}/token\",service=\"local\",scope=\"repo\"\r\n"
                );
                send(&mut st, 401, &wa, b"unauthorized");
            } else if method == "POST" && path.ends_with("/blobs/uploads/") {
                let loc = format!("Location: http://{addr}/v2/org/greeter/blobs/uploads/u1\r\n");
                send(&mut st, 202, &loc, b"");
            } else if method == "PUT" && path.contains("/blobs/uploads/") {
                if let Some(d) = path.split("digest=").nth(1) {
                    b_srv.lock().unwrap().insert(d.to_owned(), body);
                }
                send(&mut st, 201, "", b"");
            } else if let Some(d) = path.split("/blobs/").nth(1) {
                let found = b_srv.lock().unwrap().get(d).cloned();
                match found {
                    Some(v) => send(&mut st, 200, "", &v),
                    None => send(&mut st, 404, "", b""),
                }
            } else if let Some(tag) = path.split("/manifests/").nth(1) {
                if method == "PUT" {
                    m_srv.lock().unwrap().insert(tag.to_owned(), body);
                    send(&mut st, 201, "", b"");
                } else {
                    match m_srv.lock().unwrap().get(tag).cloned() {
                        Some(v) => send(&mut st, 200, "", &v),
                        None => send(&mut st, 404, "", b""),
                    }
                }
            } else {
                send(&mut st, 404, "", b"");
            }
        }
    });

    let oci_ref = format!("http://{addr}/org/greeter:v1");
    let tmp = std::env::temp_dir().join(format!("terrane_native_oci_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let pull_dir = tmp.join("pulled");
    let bad_dir = tmp.join("bad_pin");

    let push_out = std::process::Command::new(native_cli)
        .current_dir(root)
        .args(["plate", "push", "greeter", &oci_ref, "--component"])
        .output()
        .expect("run native plate push");
    assert!(
        push_out.status.success(),
        "native plate push failed: stdout={} stderr={}",
        String::from_utf8_lossy(&push_out.stdout),
        String::from_utf8_lossy(&push_out.stderr)
    );
    assert!(String::from_utf8_lossy(&push_out.stdout).contains("plate push ok: 'greeter'"));

    let pull_out = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "plate",
            "pull",
            &oci_ref,
            "--out",
            &pull_dir.display().to_string(),
        ])
        .output()
        .expect("run native plate pull");
    assert!(
        pull_out.status.success(),
        "native plate pull failed: stdout={} stderr={}",
        String::from_utf8_lossy(&pull_out.stdout),
        String::from_utf8_lossy(&pull_out.stderr)
    );
    assert!(String::from_utf8_lossy(&pull_out.stdout).contains("plate pull ok: 'greeter'"));
    assert!(pull_dir.join("_plate.trn.v.md").is_file());
    assert!(pull_dir.join(".trn/main.trn").is_file());
    let comp_bytes =
        fs::read(pull_dir.join(".trn/build/plate.component.wasm")).expect("read pulled component");
    assert!(terrane::wasm::is_wasm_component(&comp_bytes));
    let comp_res = terrane::wasm::run_component_typed(
        &comp_bytes,
        "main",
        &[terrane::wasm::TypedVal::Bytes(b"OCI".to_vec())],
        &terrane::wasm::RunConfig::default(),
    )
    .expect("execute pulled OCI component");
    assert_eq!(comp_res.stdout, "Hello, OCI!\n");

    let bad_out = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "plate",
            "pull",
            &oci_ref,
            "--hash",
            "blake3:0000000000000000000000000000000000000000000000000000000000000000",
            "--out",
            &bad_dir.display().to_string(),
        ])
        .output()
        .expect("run native plate pull bad pin");
    assert!(
        !bad_out.status.success(),
        "mismatched BLAKE3 pin must fail closed"
    );

    stop.store(true, Ordering::Relaxed);
    let _ = srv.join();
    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[allow(clippy::too_many_lines)]
fn assert_native_serve_orders_api(native_cli: &std::path::Path, root: &std::path::Path) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;

    let mut child = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "serve",
            "orders_api",
            "--host",
            "127.0.0.1",
            "--port",
            "0",
            "--verify",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn terrane-native serve orders_api");

    let stdout = child.stdout.take().expect("piped stdout");
    let mut reader = BufReader::new(stdout);
    let mut port: Option<u16> = None;
    for _ in 0..16 {
        let mut line = String::new();
        let n = reader.read_line(&mut line).expect("read banner line");
        if n == 0 {
            break;
        }
        if let Some((_, tail)) = line.split_once("listening on http://127.0.0.1:") {
            port = tail.trim().parse::<u16>().ok();
            break;
        }
    }
    let Some(port) = port else {
        let _ = child.kill();
        let out = child.wait_with_output().expect("wait failed serve");
        panic!(
            "terrane-native serve failed to bind port: stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let addr = format!("127.0.0.1:{port}");
    let send = |method: &str, path: &str, body: &str| -> (u16, String, String) {
        let mut s = TcpStream::connect(&addr).expect("connect bare-metal TCP server");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).expect("write req");
        s.flush().expect("flush");
        let mut raw = String::new();
        s.read_to_string(&mut raw).expect("read resp");
        let (hdrs, rbody) = raw.split_once("\r\n\r\n").expect("split HTTP resp");
        let st = hdrs
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse::<u16>().ok())
            .expect("HTTP status");
        (st, hdrs.to_owned(), rbody.to_owned())
    };

    let (s1, h1, b1) = send("GET", "/health", "");
    assert_eq!(s1, 200);
    assert!(h1.contains("X-Terrane-Fuel:"), "missing fuel hdr: {h1}");
    assert_eq!(b1, r#"{"service":"orders_api","status":"ok"}"#);

    let (s2, _, b2) = send("POST", "/orders", r#"{"id":"ord-42","cents":1999}"#);
    assert_eq!(s2, 201);
    assert_eq!(b2, r#"{"id":"ord-42","cents":1999,"paid":false}"#);

    let (s3, _, _) = send("POST", "/orders", r#"{"id":"ord-42","cents":1999}"#);
    assert_eq!(s3, 409);

    let (s4, _, b4) = send("GET", "/orders/ord-42", "");
    assert_eq!(s4, 200);
    assert_eq!(b4, r#"{"id":"ord-42","cents":1999,"paid":false}"#);

    let (s5, _, b5) = send("POST", "/orders/ord-42/pay", "");
    assert_eq!(s5, 200);
    assert_eq!(b5, r#"{"id":"ord-42","cents":1999,"paid":true}"#);

    let (s6, _, _) = send("POST", "/orders/ord-42/pay", "");
    assert_eq!(s6, 409);

    let (s7, h7, _) = send("PUT", "/orders/ord-42", "{}");
    assert_eq!(s7, 405);
    assert!(h7.contains("Allow: GET, DELETE"), "missing Allow: {h7}");

    let (s8, _, _) = send("GET", "/missing", "");
    assert_eq!(s8, 404);

    let (s9, _, b9) = send("DELETE", "/orders/ord-42", "");
    assert_eq!(s9, 204);
    assert_eq!(b9, "");

    let (s10, _, _) = send("GET", "/orders/ord-42", "");
    assert_eq!(s10, 404);

    let _ = child.kill();
    let _ = child.wait();
    assert_native_verify_scenarios_and_witness(native_cli, root);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_verify_scenarios_and_witness(
    native_cli: &std::path::Path,
    root: &std::path::Path,
) {
    let vj = std::process::Command::new(native_cli)
        .current_dir(root)
        .args(["verify", "plates/orders_api/api.trn.v.md", "--json"])
        .output()
        .expect("run native verify --json");
    assert!(vj.status.success(), "native verify --json failed");
    let vval: serde_json::Value =
        serde_json::from_slice(&vj.stdout).expect("valid verifiedmark-report/0.3 JSON");
    assert_eq!(vval["schema_version"], "verifiedmark-report/0.3");
    assert_eq!(vval["profile"], "verifiedmark-wasm/0.3");
    assert_eq!(vval["evidence"][0]["eligible"], true);
    assert_eq!(vval["passed"], true);
    assert!(vval["summary"]["proofs_proved"].as_u64().unwrap_or(0) >= 40);
    assert_eq!(vval["summary"]["examples_checked"].as_u64().unwrap_or(0), 8);

    // Adversarial fail-closed bare-metal scenario check: wrong table expectation must fail with stage="scenario".
    let stmp = std::env::temp_dir().join(format!("terrane_native_sc_fail_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stmp);
    fs::create_dir_all(stmp.join(".trn")).expect("mkdir sc_fail");
    fs::write(
        stmp.join("bad_ex.trn.v.md"),
        "# bad_ex\n## Permissions\n- Only: `pure`\n## Behavior\n### `inc(x: int) -> int`\n| x | returns |\n| --- | --- |\n| 5 | 99 |\n",
    )
    .expect("write bad_ex spec");
    fs::write(
        stmp.join(".trn/bad_ex.trn"),
        "(module bad_ex (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))",
    )
    .expect("write bad_ex trn");
    let bad_vj = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "verify",
            &stmp.join("bad_ex.trn.v.md").display().to_string(),
            "--json",
        ])
        .output()
        .expect("run native verify bad_ex --json");
    let _ = fs::remove_dir_all(&stmp);
    assert!(
        !bad_vj.status.success(),
        "wrong table example must fail closed on bare metal"
    );
    let bval: serde_json::Value =
        serde_json::from_slice(&bad_vj.stdout).expect("bad_ex JSON report");
    assert_eq!(bval["passed"], false);
    assert_eq!(bval["diagnostics"][0]["stage"], "scenario");

    // Bare-metal Z3 counterexample witness check (mirrors VerifiedMark check-shared-execution.py):
    let wtmp = std::env::temp_dir().join(format!("terrane_native_z3_wit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&wtmp);
    fs::create_dir_all(wtmp.join(".trn")).expect("mkdir z3_wit");
    fs::write(
        wtmp.join("limit.trn.v.md"),
        "# Limit\n## Permissions\n- Only: `pure`\n## Behavior\n### `within_limit(value: i64) -> bool`\n- Returns `result == (value <= 7)`\n| value | returns |\n| --- | --- |\n| 6 | true |\n| 7 | true |\n| 8 | false |\n",
    )
    .expect("write limit spec");
    fs::write(
        wtmp.join(".trn/limit.trn"),
        "(module limit (fn within_limit (params (val value i64)) (eff) (ret bool) (body (ret (lt value 7)))))",
    )
    .expect("write limit bad trn");
    let wj = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "verify",
            "--json",
            &wtmp.join("limit.trn.v.md").display().to_string(),
        ])
        .output()
        .expect("run native verify limit --json");
    let _ = fs::remove_dir_all(&wtmp);
    assert!(!wj.status.success(), "off-by-one boundary must fail proof");
    let wval: serde_json::Value = serde_json::from_slice(&wj.stdout).expect("limit JSON report");
    assert_eq!(wval["passed"], false);
    assert_eq!(wval["stage"], "proof");
    assert_eq!(wval["diagnostics"][0]["witness"]["inputs"]["value"], "7");
    assert_native_verify_fuzz_and_witness(native_cli, root);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_verify_fuzz_and_witness(native_cli: &std::path::Path, root: &std::path::Path) {
    for (spec, min_examples) in [
        ("plates/examples/hello_world.trn.v.md", 1u64),
        ("plates/examples/ring_math.trn.v.md", 105u64),
        ("plates/std/alloc/blake3.trn.v.md", 24u64),
        ("plates/std/alloc/clock_cache.trn.v.md", 24u64),
        ("plates/std/alloc/heap.trn.v.md", 54u64),
    ] {
        let fj = std::process::Command::new(native_cli)
            .current_dir(root)
            .args(["verify", spec, "--json"])
            .output()
            .expect("run native verify fuzz spec");
        assert!(
            fj.status.success(),
            "native verify {spec} failed: {}",
            String::from_utf8_lossy(&fj.stdout)
        );
        let fval: serde_json::Value = serde_json::from_slice(&fj.stdout).expect("fuzz JSON");
        assert_eq!(fval["passed"], true);
        assert!(fval["summary"]["examples_checked"].as_u64().unwrap_or(0) >= min_examples);
    }

    let ftmp = std::env::temp_dir().join(format!("terrane_native_fuzz_wit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&ftmp);
    fs::create_dir_all(ftmp.join(".trn")).expect("mkdir fuzz_wit");
    fs::write(
        ftmp.join("bad_fuzz.trn.v.md"),
        "# BadFuzz\n## Permissions\n- Only: `pure`\n## Behavior\n### `within_limit(value: int) -> bool`\nChecks limit.\n#### Fuzz (32 runs, `value`: int(-10..=20))\n- `within_limit(value) == (value <= 7)`\n",
    )
    .expect("write bad fuzz spec");
    fs::write(
        ftmp.join(".trn/bad_fuzz.trn"),
        "(module bad_fuzz (fn within_limit (params (val value i64)) (eff) (ret bool) (body (ret (lt value 7)))))",
    )
    .expect("write bad fuzz trn");
    let nf = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "verify",
            "--json",
            &ftmp.join("bad_fuzz.trn.v.md").display().to_string(),
        ])
        .output()
        .expect("run native verify bad fuzz");
    let _ = fs::remove_dir_all(&ftmp);
    assert!(!nf.status.success(), "falsified fuzz spec must fail");
    let nval: serde_json::Value = serde_json::from_slice(&nf.stdout).expect("bad fuzz JSON");
    assert_eq!(nval["passed"], false);
    assert_eq!(nval["stage"], "scenario");
    assert_eq!(nval["diagnostics"][0]["witness"]["kind"], "fuzz");
    assert!(nval["diagnostics"][0]["witness"]["seed"].is_u64());
    assert_eq!(nval["diagnostics"][0]["witness"]["inputs"]["value"], "7");
    assert_native_cli_json_parity(native_cli, root);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_cli_json_parity(native_cli: &std::path::Path, root: &std::path::Path) {
    let run_json = |args: &[&str]| -> serde_json::Value {
        let out = std::process::Command::new(native_cli)
            .current_dir(root)
            .args(args)
            .output()
            .expect("run native --json");
        assert!(
            out.status.success(),
            "native {:?} failed: stdout={} stderr={}",
            args,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).expect("parse native --json")
    };
    let lex = run_json(&["lex", "plates/std/core/.trn/fmt.trn", "--json"]);
    assert_eq!(lex["ok"], true);
    let ntoks = lex["tokens"].as_u64().unwrap_or(0);
    assert!(ntoks > 100 && ntoks < 100_000, "lex tokens={ntoks}");
    let parse = run_json(&["parse", "plates/std/core/.trn/fmt.trn", "--json"]);
    assert_eq!(parse["ok"], true);
    assert!(parse["nodes"].as_u64().unwrap_or(0) > 100);
    let chk = run_json(&["check", "plates/std/core/.trn/fmt.trn", "--json"]);
    assert_eq!(chk["ok"], true);
    assert_eq!(chk["errors"], 0);
    let prv = run_json(&["prove", "plates/std/core/.trn/fmt.trn", "--json"]);
    assert_eq!(prv["passed"], true);
    assert!(prv["proved"].as_u64().unwrap_or(0) >= 10);
    let lnt = run_json(&["lint", "plates/std/core", "--profile", "wasm", "--json"]);
    assert_eq!(lnt["ok"], true);
    assert_eq!(lnt["failed"], 0);
    assert!(lnt["checked"].as_u64().unwrap_or(0) >= 8);
    let grp = run_json(&["graph", "plates/std/core/.trn/fmt.trn", "--json"]);
    assert_eq!(grp["module"], "std/core/fmt");
    assert_eq!(grp["root_hash"].as_str().unwrap_or("").len(), 16);
    let ins = run_json(&["plate", "inspect", "greeter", "--json"]);
    assert_eq!(ins["name"], "greeter");
    assert_eq!(ins["entrypoint"], "greeter/main::main");
    let tst = run_json(&["test", "plates", "--filter", "json_suite", "--json"]);
    assert_eq!(tst["passed"], true);
    assert_eq!(tst["specs_run"], 1);
    assert_eq!(tst["specs_passed"], 1);
    assert!(tst["tests_passed"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(tst["results"][0]["spec"], "std/json/tests/json_suite");
    let tmp = std::env::temp_dir().join(format!("terrane_native_json_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let init_dir = tmp.join("demo").display().to_string();
    let ini = run_json(&["init", &init_dir, "--json"]);
    assert_eq!(ini["project"], "demo");
    assert_eq!(ini["mode"], "app");
    assert_eq!(ini["files"].as_array().expect("init files").len(), 10);
    let init_ver = std::process::Command::new(native_cli)
        .current_dir(tmp.join("demo"))
        .arg("verify")
        .output()
        .expect("run native verify in scaffolded project");
    assert!(
        init_ver.status.success(),
        "bare verify in scaffolded project failed: {}",
        String::from_utf8_lossy(&init_ver.stderr)
    );
    let bad_lint = std::process::Command::new(native_cli)
        .current_dir(root)
        .args([
            "lint",
            "tests/conformance/verifiedmark/invalid",
            "--profile",
            "core",
            "--json",
        ])
        .output()
        .expect("run native lint invalid --json");
    assert!(!bad_lint.status.success(), "invalid lint must fail");
    let blj: serde_json::Value =
        serde_json::from_slice(&bad_lint.stdout).expect("parse invalid lint JSON");
    assert_eq!(blj["ok"], false);
    assert!(blj["failed"].as_u64().unwrap_or(0) >= 6);
    let out_bin = tmp.join("greeter.bin").display().to_string();
    let bld = run_json(&[
        "build",
        "plates/greeter",
        "--native",
        "-o",
        &out_bin,
        "--json",
    ]);
    assert_eq!(bld["native"], true);
    assert!(bld["bytes"].as_u64().unwrap_or(0) > 1000);
    assert_native_verify_imports_e2e(native_cli, &tmp);
    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn assert_native_verify_imports_e2e(native_cli: &std::path::Path, tmp: &std::path::Path) {
    let imp_dir = tmp.join("imp_test");
    fs::create_dir_all(imp_dir.join(".trn")).expect("mkdir imp_test");
    fs::write(
        imp_dir.join("bad_imp.trn.v.md"),
        "# bad_imp\n## Permissions\n- Only: `pure`\n## Imports\n- `dep` from `./missing.cs.v.md`\n## Behavior\n### `id(x: int) -> int`\n- Returns `result == x`\n",
    )
    .expect("write bad_imp spec");
    fs::write(
        imp_dir.join(".trn/bad_imp.trn"),
        "(module bad_imp (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
    )
    .expect("write bad_imp trn");
    let bad = std::process::Command::new(native_cli)
        .current_dir(&imp_dir)
        .args(["verify", "bad_imp.trn.v.md", "--json"])
        .output()
        .expect("run native verify bad_imp");
    assert!(!bad.status.success(), "missing ## Imports must fail");
    let bval: serde_json::Value = serde_json::from_slice(&bad.stdout).expect("bad_imp JSON");
    assert_eq!(bval["passed"], false);
    assert_eq!(bval["stage"], "dependencies");
    assert!(
        bval["diagnostics"][0]["message"]
            .as_str()
            .unwrap_or("")
            .contains("missing.cs.v.md")
    );
    let dep_src = "# dep\n## Permissions\n- Only: `pure`\n## Behavior\n### `helper() -> int`\n";
    fs::write(imp_dir.join("dep.cs.v.md"), dep_src).expect("write dep.cs.v.md");
    let dep_sha = terrane::wasm::call_cli_bytes(
        "sha256_hex",
        &[terrane::wasm::WasmArg::Bytes(dep_src.as_bytes())],
        1_000_000,
    )
    .expect("sha256 dep");
    let dep_hex = String::from_utf8(dep_sha).expect("utf8 sha");
    fs::write(
        imp_dir.join("dep.cs.v.md.verified.json"),
        format!(
            "{{\"schema_version\":\"verifiedmark-report/0.3\",\"profile\":\"verifiedmark-dotnet/0.3\",\"passed\":true,\"digests\":{{\"dep.cs.v.md\":\"sha256:{dep_hex}\"}},\"evidence\":[{{\"spec\":\"dep.cs.v.md\",\"spec_digest\":\"sha256:{dep_hex}\",\"core\":\"verifiedmark-core/0.3\",\"profile\":\"verifiedmark-dotnet/0.3\",\"effective_policy\":{{\"permissions\":{{\"mode\":\"only\",\"capabilities\":[\"pure\"]}},\"overflow\":\"unbounded\"}},\"checked_inputs\":{{}},\"eligible\":true}}]}}"
        ),
    )
    .expect("write sidecar");
    fs::write(
        imp_dir.join("ok_imp.trn.v.md"),
        "# ok_imp\n## Permissions\n- Only: `pure`\n## Imports\n- `dep` from `./dep.cs.v.md`\n## Behavior\n### `id(x: int) -> int`\n- Returns `result == x`\n",
    )
    .expect("write ok_imp spec");
    fs::write(
        imp_dir.join(".trn/ok_imp.trn"),
        "(module ok_imp (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
    )
    .expect("write ok_imp trn");
    let ok = std::process::Command::new(native_cli)
        .current_dir(&imp_dir)
        .args(["verify", "ok_imp.trn.v.md", "--json"])
        .output()
        .expect("run native verify ok_imp");
    assert!(
        ok.status.success(),
        "attested ## Imports must pass: {}",
        String::from_utf8_lossy(&ok.stdout)
    );
    let oval: serde_json::Value = serde_json::from_slice(&ok.stdout).expect("ok_imp JSON");
    assert_eq!(oval["passed"], true);
    assert_eq!(oval["summary"]["proofs_proved"], 1);
}
