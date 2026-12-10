//! Tests de integracion del CLI de WoW Cursors.
//!
//! Corren el binario real (env!("CARGO_BIN_EXE_wow-cursors")) y verifican
//! "--version", "-V", "--help", "-h", "--list" y "--export", ademas del manejo
//! de argumentos desconocidos y de una config.json corrupta. Nunca corren
//! "--apply" ni "--restore", asi que no escriben en el registro de Windows (a
//! lo sumo lo leen, para que --list muestre el estado real).
//!
//! Cada ejecucion usa un APPDATA y un LOCALAPPDATA temporales (unicos por test)
//! para no depender de la config ni de la carpeta de cursores del usuario: la
//! app lee config.json de APPDATA\WoWCursors y los .cur de
//! LOCALAPPDATA\Microsoft\Windows\Cursors. El directorio temporal se borra
//! (best effort) al terminar.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_wow-cursors");
const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

/// Directorio temporal unico por test; se borra (best effort) en Drop.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("wowcursors-test-{}-{}", std::process::id(), n));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path)
            .unwrap_or_else(|e| panic!("no pude crear {}: {}", path.display(), e));
        TempDir { path }
    }

    fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Corre el binario con APPDATA y LOCALAPPDATA apuntando a un directorio
/// temporal (para que la app no lea la configuracion ni la carpeta de cursores
/// reales del usuario).
///
/// Tiene timeout propio: un comando de CLI nunca deberia colgarse, y si por un
/// bug abre la GUI (por ejemplo, un argumento desconocido), el test falla con
/// un mensaje claro en vez de dejar colgado el job de CI.
fn run(args: &[&str], appdata: &Path) -> Output {
    const TIMEOUT: Duration = Duration::from_secs(60);

    let mut child = Command::new(BIN)
        .args(args)
        .env("APPDATA", appdata)
        .env("LOCALAPPDATA", appdata)
        .current_dir(MANIFEST_DIR)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("no pude ejecutar {} {:?}: {}", BIN, args, e));

    let mut child_stdout = child.stdout.take().expect("stdout sin pipe");
    let mut child_stderr = child.stderr.take().expect("stderr sin pipe");
    let stdout_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = child_stdout.read_to_end(&mut buf);
        buf
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = child_stderr.read_to_end(&mut buf);
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => panic!("no pude esperar al proceso {:?}: {}", args, e),
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "{} {:?} no termino en {} s: quedo colgado (¿abrio la GUI en vez de hacer CLI?)",
                BIN,
                args,
                TIMEOUT.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let stdout = stdout_thread.join().expect("el thread de stdout paniqueo");
    let stderr = stderr_thread.join().expect("el thread de stderr paniqueo");
    Output {
        status,
        stdout,
        stderr,
    }
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Contexto util para los mensajes de assert de una corrida.
fn describe(out: &Output) -> String {
    format!("stdout: {:?}\nstderr: {:?}", stdout_of(out), stderr_of(out))
}

/// Codigo de salida; falla con contexto si el proceso murio por una senal.
fn exit_code(out: &Output) -> i32 {
    match out.status.code() {
        Some(code) => code,
        None => panic!(
            "el proceso termino anormalmente (status {:?})\n{}",
            out.status,
            describe(out)
        ),
    }
}

/// Lee un archivo del paquete. Prueba CARGO_MANIFEST_DIR/<rel> y tambien
/// CARGO_MANIFEST_DIR/app/<rel> por si el paquete pasara a estar en la raiz.
fn read_manifest_file(rel: &str) -> String {
    let candidates = [
        Path::new(MANIFEST_DIR).join(rel),
        Path::new(MANIFEST_DIR).join("app").join(rel),
    ];
    for path in &candidates {
        if let Ok(text) = fs::read_to_string(path) {
            return text;
        }
    }
    panic!(
        "no encontre {} (probe {:?})",
        rel,
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
    );
}

/// Version del paquete: parseo simple de la seccion [package] de Cargo.toml.
fn package_version() -> String {
    let toml = read_manifest_file("Cargo.toml");
    let mut in_package = false;
    for raw in toml.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some(rest) = line.strip_prefix("version") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        let end = rest
            .find('"')
            .expect("version sin comilla de cierre en Cargo.toml");
        return rest[..end].to_string();
    }
    panic!("no encontre [package] version en Cargo.toml");
}

// ---------------------------------------------------------------------------
// lectura de library.json
// ---------------------------------------------------------------------------

struct RoleInfo {
    id: String,
    default: String,
}

struct LibraryInfo {
    roles: Vec<RoleInfo>,
}

/// Roles de la libreria (app/assets/library.json) con su entrada por defecto.
/// Usa serde_json, que ya es dependencia normal del paquete y por lo tanto
/// esta disponible desde los tests de integracion.
fn library_info() -> LibraryInfo {
    let raw = read_manifest_file("assets/library.json");
    let json: serde_json::Value =
        serde_json::from_str(&raw).unwrap_or_else(|e| panic!("library.json invalido: {}", e));
    let roles = json
        .get("roles")
        .and_then(|v| v.as_array())
        .unwrap_or_else(|| panic!("library.json sin array roles"));
    let roles = roles
        .iter()
        .map(|role| RoleInfo {
            id: role
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("rol sin id: {}", role))
                .to_string(),
            default: role
                .get("default")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("rol sin default: {}", role))
                .to_string(),
        })
        .collect::<Vec<_>>();
    assert_eq!(roles.len(), 17, "library.json deberia tener 17 roles");
    LibraryInfo { roles }
}

// ---------------------------------------------------------------------------
// archivos exportados
// ---------------------------------------------------------------------------

/// Archivos regulares de un directorio, ordenados.
fn regular_files(dir: &Path) -> Vec<PathBuf> {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("no pude leer {}: {}", dir.display(), e));
    let mut files = Vec::new();
    for entry in entries {
        let entry =
            entry.unwrap_or_else(|e| panic!("entrada ilegible en {}: {}", dir.display(), e));
        let file_type = entry.file_type().unwrap_or_else(|e| {
            panic!("no pude leer el tipo de {}: {}", entry.path().display(), e)
        });
        if file_type.is_file() {
            files.push(entry.path());
        }
    }
    files.sort();
    files
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_else(|| panic!("ruta sin nombre de archivo: {}", path.display()))
        .to_string_lossy()
        .into_owned()
}

/// Stem del archivo exportado, sin el prefijo "wow-" y en minusculas.
fn cursor_stem(path: &Path) -> String {
    let stem = path
        .file_stem()
        .unwrap_or_else(|| panic!("ruta sin nombre de archivo: {}", path.display()))
        .to_string_lossy()
        .to_ascii_lowercase();
    let stripped = stem.strip_prefix("wow-").map(|rest| rest.to_string());
    stripped.unwrap_or(stem)
}

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn names(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|p| file_name(p)).collect()
}

// ---------------------------------------------------------------------------
// 1. --version
// ---------------------------------------------------------------------------

#[test]
fn version_matches_cargo_toml() {
    let tmp = TempDir::new();
    let out = run(&["--version"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "--version deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("WoW Cursors v"),
        "stdout no menciona \"WoW Cursors v\"; {}",
        describe(&out)
    );

    let expected = format!("WoW Cursors v{}", package_version());
    assert!(
        stdout.contains(&expected),
        "esperaba {:?} en stdout; {}",
        expected,
        describe(&out)
    );
}

// ---------------------------------------------------------------------------
// 2. --help
// ---------------------------------------------------------------------------

#[test]
fn help_lists_all_cli_flags() {
    let tmp = TempDir::new();
    let out = run(&["--help"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "--help deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("WoW Cursors v"),
        "la ayuda no muestra la version; {}",
        describe(&out)
    );
    // "--force" tiene que estar documentado en la ayuda (plan C5).
    for flag in [
        "--apply",
        "--restore",
        "--list",
        "--export",
        "--version",
        "--force",
    ] {
        assert!(
            stdout.contains(flag),
            "la ayuda no menciona {}; {}",
            flag,
            describe(&out)
        );
    }
}

// ---------------------------------------------------------------------------
// 3. --export <tmp>: 17 archivos validos y un archivo por rol
// ---------------------------------------------------------------------------

#[test]
fn export_writes_seventeen_valid_cursor_files() {
    let tmp = TempDir::new();
    let out_dir = tmp.join("cursores");
    let out = run(
        &[
            "--export",
            out_dir.to_str().expect("ruta temporal no UTF-8"),
        ],
        &tmp.join("appdata"),
    );
    assert_eq!(
        exit_code(&out),
        0,
        "--export deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Exportados 17 "),
        "esperaba que exportara 17 cursores; {}",
        describe(&out)
    );
    assert!(out_dir.is_dir(), "no se creo {}", out_dir.display());

    let files = regular_files(&out_dir);
    let file_names = names(&files);
    assert_eq!(
        files.len(),
        17,
        "esperaba 17 archivos en {}; encontre {:?}",
        out_dir.display(),
        file_names
    );

    for path in &files {
        let name = file_name(path);
        let ext = ext_lower(path);
        assert!(name.starts_with("wow-"), "{} no empieza con \"wow-\"", name);
        assert!(ext == "cur" || ext == "ani", "{} no es .cur ni .ani", name);

        let data =
            fs::read(path).unwrap_or_else(|e| panic!("no pude leer {}: {}", path.display(), e));
        assert!(
            data.len() > 500,
            "{} pesa {} bytes, esperaba > 500",
            name,
            data.len()
        );

        if ext == "cur" {
            assert!(data.len() >= 4, "{} es demasiado corto", name);
            // ICONDIR: bytes[0..2] reserved, bytes[2..4] type (2 = cursor).
            assert_eq!(
                &data[2..4],
                &[2, 0],
                "{} no tiene el tipo 2 (cursor) en el header ICONDIR",
                name
            );
        } else {
            assert!(
                data.starts_with(b"RIFF"),
                "{} no empieza con \"RIFF\"",
                name
            );
            assert!(
                data.windows(4).any(|w| w == b"ACON"),
                "{} (.ani) no contiene \"ACON\"",
                name
            );
        }
    }

    // Cada rol de library.json debe tener su archivo. Se tolera el formato
    // viejo (wow-<rol>.<cur|ani>) y el nuevo (wow-<rol>-<entry-id>).
    let library = library_info();
    let mut usados: HashSet<String> = HashSet::new();
    for role in &library.roles {
        let role_lower = role.id.to_ascii_lowercase();
        let found = files.iter().find(|path| {
            let stem = cursor_stem(path);
            stem == role_lower
                || stem
                    .strip_prefix(&role_lower)
                    .is_some_and(|rest| rest.starts_with('-'))
        });
        let path = found.unwrap_or_else(|| {
            panic!(
                "falta el archivo del rol {:?}; exportados: {:?}",
                role.id, file_names
            )
        });

        let name = file_name(path);
        let stem = cursor_stem(path);
        assert!(
            usados.insert(name.clone()),
            "{} quedo asignado a mas de un rol",
            name
        );

        if stem != role_lower {
            // Formato nuevo: el sufijo debe ser el entry id por defecto.
            let entry_id = stem
                .strip_prefix(&role_lower)
                .and_then(|rest| rest.strip_prefix('-'))
                .unwrap_or_else(|| panic!("nombre inesperado {} para el rol {:?}", name, role.id));
            assert!(
                entry_id.eq_ignore_ascii_case(&role.default),
                "{} deberia llevar el entry por defecto {:?} del rol {:?}",
                name,
                role.default,
                role.id
            );
        }
    }
    assert_eq!(
        usados.len(),
        17,
        "los 17 archivos deberian corresponder a los 17 roles; exportados: {:?}",
        file_names
    );
}

// ---------------------------------------------------------------------------
// 4. --export a un directorio que todavia no existe
// ---------------------------------------------------------------------------

#[test]
fn export_creates_missing_directory() {
    let tmp = TempDir::new();
    let out_dir = tmp.join("todavia").join("no").join("existe");
    assert!(
        !out_dir.exists(),
        "precondicion: {} no deberia existir",
        out_dir.display()
    );

    let out = run(
        &[
            "--export",
            out_dir.to_str().expect("ruta temporal no UTF-8"),
        ],
        &tmp.join("appdata"),
    );
    assert_eq!(
        exit_code(&out),
        0,
        "--export deberia salir con 0; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).contains("Exportados 17 "),
        "esperaba que exportara 17 cursores; {}",
        describe(&out)
    );
    assert!(
        out_dir.is_dir(),
        "la app no creo el directorio {}",
        out_dir.display()
    );
    assert_eq!(
        regular_files(&out_dir).len(),
        17,
        "esperaba 17 archivos en {}",
        out_dir.display()
    );
}

// ---------------------------------------------------------------------------
// 5. --export sin argumento: imprime el uso y sale bien
// ---------------------------------------------------------------------------

#[test]
fn export_without_argument_prints_usage() {
    let tmp = TempDir::new();
    let out = run(&["--export"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        2,
        "--export sin argumento deberia salir con 2 (error de uso); {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("uso:"),
        "esperaba \"uso:\" en stderr; {}",
        describe(&out)
    );
}

// ---------------------------------------------------------------------------
// 6. --export sobre una ruta que es un archivo: ERROR sin panico
// ---------------------------------------------------------------------------

#[test]
fn export_to_file_path_reports_error_without_panicking() {
    let tmp = TempDir::new();
    let target = tmp.join("soy-un-archivo");
    fs::write(&target, b"no soy un directorio").expect("no pude crear el archivo de prueba");

    let out = run(
        &["--export", target.to_str().expect("ruta temporal no UTF-8")],
        &tmp.join("appdata"),
    );

    let code = match out.status.code() {
        Some(code) => code,
        None => panic!(
            "--export sobre un archivo termino por una senal (status {:?})\n{}",
            out.status,
            describe(&out)
        ),
    };
    assert_eq!(
        code,
        1,
        "--export sobre un archivo deberia salir con 1; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("ERROR"),
        "esperaba \"ERROR\" en stderr; {}",
        describe(&out)
    );
}

// ---------------------------------------------------------------------------
// 7. -V y -h: los atajos cortos de --version y --help
// ---------------------------------------------------------------------------

#[test]
fn short_flags_work_like_long_flags() {
    let tmp = TempDir::new();

    let out = run(&["-V"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "-V deberia salir con 0; {}",
        describe(&out)
    );
    let expected = format!("WoW Cursors v{}", package_version());
    assert!(
        stdout_of(&out).contains(&expected),
        "esperaba {:?} en -V; {}",
        expected,
        describe(&out)
    );

    let out = run(&["-h"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "-h deberia salir con 0; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    for flag in ["--apply", "--restore", "--list", "--export"] {
        assert!(
            stdout.contains(flag),
            "-h no menciona {}; {}",
            flag,
            describe(&out)
        );
    }
}

// ---------------------------------------------------------------------------
// 8. argumento desconocido: uso en stderr y exit 2 (nunca abre la GUI)
// ---------------------------------------------------------------------------

#[test]
fn unknown_argument_prints_usage_and_exits_2() {
    let tmp = TempDir::new();
    let out = run(&["--nope"], &tmp.join("appdata"));

    assert_eq!(
        exit_code(&out),
        2,
        "un argumento desconocido deberia salir con 2 (error de uso); {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).to_ascii_lowercase().contains("uso"),
        "esperaba el texto de uso en stderr; {}",
        describe(&out)
    );
}

// ---------------------------------------------------------------------------
// 9. --list: los 17 roles de library.json, uno por linea y con su id
// ---------------------------------------------------------------------------

#[test]
fn list_prints_all_seventeen_roles() {
    let tmp = TempDir::new();
    let out = run(&["--list"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    assert!(
        stdout.to_ascii_uppercase().contains("ROL"),
        "--list no muestra el encabezado de la tabla; {}",
        describe(&out)
    );

    let library = library_info();
    for role in &library.roles {
        let found = stdout
            .lines()
            .any(|line| line.split_whitespace().next() == Some(role.id.as_str()));
        assert!(
            found,
            "--list no incluye el rol {:?} al principio de una linea; {}",
            role.id,
            describe(&out)
        );
    }
}

// ---------------------------------------------------------------------------
// 10. --list lee la config: cada rol aparece con la entrada asignada
// ---------------------------------------------------------------------------

#[test]
fn list_reads_assignments_from_config() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let cfg_dir = appdata.join("WoWCursors");
    fs::create_dir_all(&cfg_dir).expect("no pude crear el directorio de config");

    let library = library_info();
    let assign: BTreeMap<String, String> = library
        .roles
        .iter()
        .map(|role| (role.id.clone(), role.default.clone()))
        .collect();
    let config = serde_json::json!({ "assign": assign });
    fs::write(
        cfg_dir.join("config.json"),
        serde_json::to_string_pretty(&config).expect("no pude serializar la config de prueba"),
    )
    .expect("no pude escribir config.json");

    let out = run(&["--list"], &appdata);
    assert_eq!(
        exit_code(&out),
        0,
        "--list con config valida deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    for role in &library.roles {
        assert!(
            stdout.contains(&role.default),
            "--list no muestra la entrada {:?} asignada al rol {:?}; {}",
            role.default,
            role.id,
            describe(&out)
        );
    }
}

// ---------------------------------------------------------------------------
// 11. config.json corrupta: no crashea, se archiva como .json.bad y --list anda
// ---------------------------------------------------------------------------

#[test]
fn list_survives_corrupt_config() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let cfg_dir = appdata.join("WoWCursors");
    fs::create_dir_all(&cfg_dir).expect("no pude crear el directorio de config");

    let corrupt = b"{ esto no es json valido";
    let cfg = cfg_dir.join("config.json");
    fs::write(&cfg, corrupt).expect("no pude escribir la config corrupta");

    let out = run(&["--list"], &appdata);
    assert_eq!(
        exit_code(&out),
        0,
        "--list con config.json corrupta deberia salir con 0; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).to_ascii_uppercase().contains("ROL"),
        "--list no mostro la tabla con la config corrupta; {}",
        describe(&out)
    );

    assert!(
        !cfg.exists(),
        "la config corrupta no deberia quedar en {}",
        cfg.display()
    );
    let bad = cfg.with_extension("json.bad");
    assert!(
        bad.is_file(),
        "no se archivo la config corrupta como {}",
        bad.display()
    );
    assert_eq!(
        fs::read(&bad).expect("no pude leer config.json.bad"),
        corrupt,
        "config.json.bad deberia conservar el contenido original"
    );
}

// ---------------------------------------------------------------------------
// 12. --list no modifica la config del usuario
// ---------------------------------------------------------------------------

#[test]
fn list_does_not_write_config() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let out = run(&["--list"], &appdata);
    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia salir con 0; {}",
        describe(&out)
    );

    let cfg = appdata.join("WoWCursors").join("config.json");
    assert!(
        !cfg.exists(),
        "--list no deberia crear {} (solo lee)",
        cfg.display()
    );
}
