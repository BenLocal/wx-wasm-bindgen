use anyhow::{bail, Error};
use clap::Parser;
use std::io::Write as _;
use std::process;
use std::{io::Read as _, path::PathBuf};
use wasm_bindgen_cli_support::{Bindgen, EncodeInto};

#[derive(Debug, Parser)]
#[command(
    name = "wx-wasm-bindgen",
    version,
    about,
    long_about = None,
    after_help = "Additional documentation: https://rustwasm.github.io/wasm-bindgen/reference/cli.html",
)]
struct Args {
    #[arg(long, help = "Deprecated, use `--target nodejs`")]
    nodejs: bool,
    #[arg(long, help = "Hint that JS should only be compatible with a browser")]
    browser: bool,
    #[arg(long, help = "Deprecated, use `--target web`")]
    web: bool,
    #[arg(long, help = "Deprecated, use `--target no-modules`")]
    no_modules: bool,
    #[arg(long, help = "Output a TypeScript definition file (on by default)")]
    typescript: bool,
    #[arg(long, help = "Don't emit a *.d.ts file")]
    no_typescript: bool,
    #[arg(long, help = "Don't emit imports in generated JavaScript")]
    omit_imports: bool,
    #[arg(long, value_name = "DIR", help = "Output directory")]
    out_dir: Option<PathBuf>,
    #[arg(
        long,
        value_name = "VAR",
        help = "Set a custom output filename (Without extension. Defaults to crate name)"
    )]
    out_name: Option<String>,
    #[arg(long, help = "Include otherwise-extraneous debug checks in output")]
    debug: bool,
    #[arg(long, help = "Don't demangle Rust symbol names")]
    no_demangle: bool,
    #[arg(
        long,
        value_name = "VAR",
        help = "Name of the global variable to initialize"
    )]
    no_modules_global: Option<String>,
    #[arg(long, help = "Remove the debugging `name` section of the file")]
    remove_name_section: bool,
    #[arg(long, help = "Remove the telemetry `producers` section")]
    remove_producers_section: bool,
    #[arg(long, help = "Deprecated, is runtime-detected")]
    #[allow(dead_code)]
    weak_refs: bool,
    #[arg(long, help = "Deprecated, use `-Ctarget-feature=+reference-types`")]
    reference_types: bool,
    #[arg(long, help = "Keep exports synthesized by LLD")]
    keep_lld_exports: bool,
    #[arg(long, help = "Keep debug sections in Wasm files")]
    keep_debug: bool,
    #[arg(
        long,
        value_name = "MODE",
        help = "Whether or not to use TextEncoder#encodeInto, valid values are [test, always, never]"
    )]
    encode_into: Option<String>,
    #[arg(
        long,
        value_name = "TARGET",
        help = "What type of output to generate, valid\n\
                values are [web, bundler, nodejs, no-modules, deno, experimental-nodejs-module],\n\
                and the default is [bundler]"
    )]
    target: Option<String>,
    #[arg(
        long,
        help = "Don't add WebAssembly fallback imports in generated JavaScript"
    )]
    omit_default_module_path: bool,
    #[arg(
        long,
        help = "Split linked modules out into their own files. Recommended if possible.\n\
                If a bundler is used, it needs to be set up accordingly."
    )]
    split_linked_modules: bool,
    input: PathBuf,
}

fn main() {
    env_logger::init();
    let args = Args::parse();

    let err = match rmain(&args) {
        Ok(()) => return,
        Err(e) => e,
    };
    eprintln!("error: {:?}", err);
    process::exit(1);
}

fn rmain(args: &Args) -> Result<(), Error> {
    let typescript = args.typescript || !args.no_typescript;

    let mut b = Bindgen::new();
    if let Some(name) = &args.target {
        match name.as_str() {
            "bundler" => b.bundler(true)?,
            "web" => b.web(true)?,
            "no-modules" => b.no_modules(true)?,
            "nodejs" => b.nodejs(true)?,
            "deno" => b.deno(true)?,
            "experimental-nodejs-module" => b.nodejs_module(true)?,
            s => bail!("invalid encode-into mode: `{}`", s),
        };
    }
    b.input_path(&args.input)
        .nodejs(args.nodejs)?
        .web(args.web)?
        .browser(args.browser)?
        .no_modules(args.no_modules)?
        .debug(args.debug)
        .demangle(!args.no_demangle)
        .keep_lld_exports(args.keep_lld_exports)
        .keep_debug(args.keep_debug)
        .remove_name_section(args.remove_name_section)
        .remove_producers_section(args.remove_producers_section)
        .typescript(typescript)
        .omit_imports(args.omit_imports)
        .omit_default_module_path(args.omit_default_module_path)
        .split_linked_modules(args.split_linked_modules);
    if args.reference_types {
        #[allow(deprecated)]
        b.reference_types(true);
    }
    if let Some(ref name) = args.no_modules_global {
        b.no_modules_global(name)?;
    }
    if let Some(ref name) = args.out_name {
        b.out_name(name);
    }
    if let Some(mode) = &args.encode_into {
        match mode.as_str() {
            "test" => b.encode_into(EncodeInto::Test),
            "always" => b.encode_into(EncodeInto::Always),
            "never" => b.encode_into(EncodeInto::Never),
            s => bail!("invalid encode-into mode: `{}`", s),
        };
    }

    let target = args.target.as_deref().unwrap_or("");
    wx_adapter(&mut b, target)?;

    let out_dir = match args.out_dir {
        Some(ref p) => p,
        None => bail!("the `--out-dir` argument is now required"),
    };

    warn_unsupported_features(&std::fs::read(&args.input)?);

    b.generate(out_dir)?;

    replace_wasm_names(out_dir, target == "web")
}

/// Features beyond the WebAssembly MVP that WXWebAssembly on iOS is known to accept;
/// this is what the `wasm32v1-none` target emits.
const IOS_SUPPORTED_FEATURES: &[&str] = &["mutable-globals"];

fn warn_unsupported_features(wasm: &[u8]) {
    let unsupported: Vec<String> = target_features(wasm)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !IOS_SUPPORTED_FEATURES.contains(&f.as_str()))
        .collect();
    if !unsupported.is_empty() {
        eprintln!(
            "warning: the input wasm uses features beyond the WebAssembly MVP ({}); \
             WXWebAssembly on iOS fails to compile it with `CompileError: invalid wasm file`. \
             Build it for the `wasm32v1-none` target instead.",
            unsupported.join(", ")
        );
    }
}

/// Returns the features marked as used (`+`) in the `target_features` custom section,
/// or `None` when the section is missing (e.g. stripped) or malformed.
fn target_features(wasm: &[u8]) -> Option<Vec<String>> {
    let mut rest = wasm.strip_prefix(b"\0asm")?.get(4..)?;
    while let Some((&id, tail)) = rest.split_first() {
        let (size, tail) = read_leb(tail)?;
        let (section, tail) = tail.split_at_checked(size)?;
        rest = tail;
        if id != 0 {
            continue;
        }
        let (name_len, section) = read_leb(section)?;
        let (name, mut payload) = section.split_at_checked(name_len)?;
        if name != b"target_features" {
            continue;
        }
        let (count, tail) = read_leb(payload)?;
        payload = tail;
        let mut features = Vec::new();
        for _ in 0..count {
            let (&prefix, tail) = payload.split_first()?;
            let (len, tail) = read_leb(tail)?;
            let (feature, tail) = tail.split_at_checked(len)?;
            payload = tail;
            if prefix == b'+' {
                features.push(String::from_utf8_lossy(feature).into_owned());
            }
        }
        return Some(features);
    }
    None
}

fn read_leb(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut value = 0usize;
    for (i, &b) in bytes.iter().enumerate().take(5) {
        value |= usize::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Some((value, &bytes[i + 1..]));
        }
    }
    None
}

// Emitted by wasm-bindgen-cli-support 0.2.100 in `__wbg_init` for the web target.
const FETCH_MODULE: &str = "    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }
";

fn replace_wasm_names(out_dir: &PathBuf, omit_fetch_module: bool) -> Result<(), Error> {
    let mut fetch_module_found = false;
    for entry in std::fs::read_dir(out_dir)? {
        let entry = entry?;
        let path = entry.path();
        if let Some(ext) = path.extension() {
            if ext == "js" || ext == "ts" {
                let mut content = String::new();
                std::fs::File::open(&path)?.read_to_string(&mut content)?;
                if omit_fetch_module && ext == "js" && content.contains(FETCH_MODULE) {
                    // WeChat has no fetch, and WXWebAssembly.instantiate takes the wasm
                    // file path directly, so pass `module_or_path` through untouched.
                    content = content.replace(FETCH_MODULE, "");
                    fetch_module_found = true;
                }
                if ext == "js" {
                    content = polyfill_text_encoding(&content);
                    content = refresh_memory_views(&content);
                }
                let new_content = content.replace("WebAssembly", "WXWebAssembly");
                std::fs::File::create(&path)?.write_all(new_content.as_bytes())?;
            }
        }
    }
    if omit_fetch_module && !fetch_module_found {
        bail!("fetch module not found in generated js, wasm-bindgen-cli-support output may have changed");
    }
    Ok(())
}

const DETACHED_CHECK: &str = ".byteLength === 0";

/// Makes the cached typed-array views over wasm memory (`cachedUint8ArrayMemory0` and the
/// like) rebuild whenever `wasm.memory.buffer` changes, not only when their buffer was
/// detached. After `memory.grow`, WXWebAssembly on phones can leave the old ArrayBuffer
/// attached, so a view checked by `byteLength === 0` keeps pointing at the old memory:
/// arguments are written where wasm never reads them and results are read from stale bytes.
/// The DataView cache gets the same check.
fn refresh_memory_views(content: &str) -> String {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(i) = rest.find(DETACHED_CHECK) {
        let before = &rest[..i];
        let start = before.rfind(|c: char| !is_ident(c)).map_or(0, |j| j + 1);
        let name = &before[start..];
        out.push_str(before);
        if name.starts_with("cached") && name.ends_with("Memory0") {
            out.push_str(".buffer !== wasm.memory.buffer");
        } else {
            out.push_str(DETACHED_CHECK);
        }
        rest = &rest[i + DETACHED_CHECK.len()..];
    }
    out.push_str(rest);
    // The DataView cache only compares buffers where `ArrayBuffer#detached` is missing;
    // engines that have it report the stale buffer as not detached, so compare always.
    out.replace(
        DATA_VIEW_CHECK,
        "cachedDataViewMemory0.buffer !== wasm.memory.buffer",
    )
}

const DATA_VIEW_CHECK: &str = "cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)";

const TEXT_ENCODING_POLYFILL: &str = include_str!("text_encoding.js");

/// Points the generated js at `WXTextEncoder`/`WXTextDecoder` and defines them right
/// before their first use, so the polyfill stays in the same scope as the glue code
/// (e.g. inside the IIFE of the no-modules target).
fn polyfill_text_encoding(content: &str) -> String {
    let content = replace_ident(content, "TextEncoder", "WXTextEncoder");
    let content = replace_ident(&content, "TextDecoder", "WXTextDecoder");
    let first_use = match [content.find("WXTextEncoder"), content.find("WXTextDecoder")]
        .into_iter()
        .flatten()
        .min()
    {
        Some(i) => i,
        None => return content,
    };
    let line_start = content[..first_use].rfind('\n').map_or(0, |i| i + 1);
    let mut out = String::with_capacity(content.len() + TEXT_ENCODING_POLYFILL.len());
    out.push_str(&content[..line_start]);
    out.push_str(TEXT_ENCODING_POLYFILL);
    out.push('\n');
    out.push_str(&content[line_start..]);
    out
}

/// Replaces `from` only where it appears as a whole identifier, leaving names such as
/// `cachedTextDecoder` untouched.
fn replace_ident(content: &str, from: &str, to: &str) -> String {
    let is_ident = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(i) = rest.find(from) {
        out.push_str(&rest[..i]);
        rest = &rest[i + from.len()..];
        if is_ident(out.chars().next_back()) || is_ident(rest.chars().next()) {
            out.push_str(from);
        } else {
            out.push_str(to);
        }
    }
    out.push_str(rest);
    out
}

fn wx_adapter(b: &mut Bindgen, target: &str) -> Result<(), Error> {
    if target == "web" {
        // WeChat does not support network features, and import.meta.url is invalid,
        // so this functionality should be ignored by default under the web target.
        // The fetch module is removed from the generated js in `replace_wasm_names`.
        b.omit_default_module_path(true);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_views_compare_buffers() {
        let js = "    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {\n    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {\n    if (other.byteLength === 0) {\n";
        assert_eq!(
            refresh_memory_views(js),
            "    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.buffer !== wasm.memory.buffer) {\n    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.buffer !== wasm.memory.buffer) {\n    if (other.byteLength === 0) {\n"
        );
    }

    #[test]
    fn data_view_compares_buffers() {
        let js = format!("    if (cachedDataViewMemory0 === null || {DATA_VIEW_CHECK}) {{\n");
        assert_eq!(
            refresh_memory_views(&js),
            "    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer !== wasm.memory.buffer) {\n"
        );
    }

    #[test]
    fn replace_ident_skips_longer_names() {
        assert_eq!(
            replace_ident(
                "let cachedTextDecoder = new TextDecoder('utf-8'); TextDecoderX; (TextDecoder)",
                "TextDecoder",
                "WXTextDecoder"
            ),
            "let cachedTextDecoder = new WXTextDecoder('utf-8'); TextDecoderX; (WXTextDecoder)"
        );
    }

    #[test]
    fn polyfill_is_inserted_before_first_use() {
        let js = "function f() {\n    return cachedTextEncoder.encode(a);\n}\nlet cachedTextDecoder = new TextDecoder('utf-8');\nconst cachedTextEncoder = new TextEncoder();\n";
        let out = polyfill_text_encoding(js);
        let polyfill_at = out.find(TEXT_ENCODING_POLYFILL).unwrap();
        assert!(out[..polyfill_at].ends_with("}\n"));
        assert!(out.contains("new WXTextDecoder('utf-8')"));
        assert!(out.contains("new WXTextEncoder()"));
        assert!(out.contains("cachedTextEncoder.encode(a)"));
    }

    fn custom_section(name: &str, payload: &[u8]) -> Vec<u8> {
        let mut body = vec![name.len() as u8];
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(payload);
        let mut section = vec![0, body.len() as u8];
        section.extend(body);
        section
    }

    fn module(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut wasm = b"\0asm\x01\0\0\0".to_vec();
        for section in sections {
            wasm.extend_from_slice(section);
        }
        wasm
    }

    #[test]
    fn target_features_lists_used_features() {
        let features = custom_section(
            "target_features",
            b"\x03+\x0fmutable-globals+\x0freference-types-\x08sign-ext",
        );
        let wasm = module(&[vec![1, 1, 0], custom_section("producers", b"\0"), features]);
        assert_eq!(
            target_features(&wasm),
            Some(vec![
                "mutable-globals".to_string(),
                "reference-types".to_string()
            ])
        );
    }

    #[test]
    fn target_features_is_none_without_section_or_on_bad_input() {
        assert_eq!(target_features(&module(&[vec![1, 1, 0]])), None);
        assert_eq!(target_features(b"not wasm"), None);
        let truncated = module(&[vec![0, 20, 15]]);
        assert_eq!(target_features(&truncated), None);
    }

    #[test]
    fn polyfill_is_skipped_without_text_encoding() {
        let js = "export function add(a, b) { return a + b; }\n";
        assert_eq!(polyfill_text_encoding(js), js);
    }
}
