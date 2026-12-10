//! Tests de integracion del CLI de WoW Cursors.
//!
//! Corren el binario real (env!("CARGO_BIN_EXE_wow-cursors")) y verifican
//! "--version", "-V", "--help", "-h", "--list", "--export" y "--restore"
//! (siempre con "--dry-run", o en la rama que aborta sin escribir), ademas del
//! manejo de argumentos desconocidos, la config.json corrupta y el modo
//! captura. Nunca escriben en el registro de Windows: --list, --export,
//! --restore --dry-run y el --apply que falla en la validacion solo lo leen.
//! --screenshot abre una ventana offscreen, pero eso queda en los tests
//! #[ignore] (necesitan GPU/escritorio).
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
    run_bin(Path::new(BIN), args, appdata)
}

/// Igual que `run`, pero con un binario arbitrario: lo usan los tests que
/// copian el .exe junto a un assets/library.json invalido.
fn run_bin(bin: &Path, args: &[&str], appdata: &Path) -> Output {
    const TIMEOUT: Duration = Duration::from_secs(60);

    let mut child = Command::new(bin)
        .args(args)
        .env("APPDATA", appdata)
        .env("LOCALAPPDATA", appdata)
        // Estado determinista en CI: sin el esquema aplicado en HKCU la app
        // capturaria un backup de los cursores reales del runner y los planes
        // de --restore cambiarian. El hook solo afecta la deteccion.
        .env("WOWC_QA_SCHEME_PROPIO", "1")
        .current_dir(MANIFEST_DIR)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("no pude ejecutar {} {:?}: {}", bin.display(), args, e));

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
                bin.display(),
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

// ---------------------------------------------------------------------------
// --restore, config y registro: helpers
// ---------------------------------------------------------------------------

const SCHEME_NAME: &str = "WoW Cursors";

/// Ruta de la config que lee la app (APPDATA del test).
fn config_path(appdata: &Path) -> PathBuf {
    appdata.join("WoWCursors").join("config.json")
}

/// Escribe config.json en el APPDATA temporal del test.
fn write_config(appdata: &Path, config: &serde_json::Value) {
    let dir = appdata.join("WoWCursors");
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("no pude crear {}: {}", dir.display(), e));
    let text = serde_json::to_string_pretty(config).expect("no pude serializar la config");
    fs::write(config_path(appdata), text).expect("no pude escribir config.json");
}

/// Config que marca el esquema del pack como aplicado. Sin esto, en una maquina
/// limpia la app captura un backup de los cursores reales del registro y los
/// planes de --restore dejan de ser deterministas.
fn config_esquema_aplicado() -> serde_json::Value {
    serde_json::json!({ "schema_version": 2, "last_applied": SCHEME_NAME })
}

/// Config con un backup del esquema anterior: values es rol -> ruta.
fn config_con_backup(values: &BTreeMap<String, String>) -> serde_json::Value {
    let values: serde_json::Map<String, serde_json::Value> = values
        .iter()
        .map(|(role, ruta)| (role.clone(), serde_json::Value::String(ruta.clone())))
        .collect();
    serde_json::json!({
        "schema_version": 2,
        "backup": { "default_name": "Windows Default", "values": values }
    })
}

fn ruta_utf8(path: &Path) -> String {
    path.to_str()
        .unwrap_or_else(|| panic!("ruta no UTF-8: {}", path.display()))
        .to_string()
}

/// Crea un archivo de backup falso (no vacio) y devuelve su ruta.
fn archivo_de_backup(dir: &Path, nombre: &str) -> String {
    let path = dir.join(nombre);
    fs::write(&path, b"cursor de prueba")
        .unwrap_or_else(|e| panic!("no pude crear {}: {}", path.display(), e));
    ruta_utf8(&path)
}

/// Backup con los 17 roles apuntando a archivos que existen en dir.
fn backup_completo(dir: &Path) -> BTreeMap<String, String> {
    let library = library_info();
    library
        .roles
        .iter()
        .map(|role| {
            let nombre = format!("{}.cur", role.id);
            (role.id.clone(), archivo_de_backup(dir, &nombre))
        })
        .collect()
}

/// Backup completo pero con rol apuntando a un archivo que no existe.
fn backup_con_archivo_faltante(dir: &Path, rol: &str) -> (BTreeMap<String, String>, String) {
    let mut values = backup_completo(dir);
    let faltante = ruta_utf8(&dir.join(format!("no-existe-{rol}.cur")));
    values.insert(rol.to_string(), faltante.clone());
    (values, faltante)
}

/// Copia el binario a un directorio temporal junto a un assets/library.json
/// estructuralmente invalido (JSON valido, libreria sin roles). Sirve para
/// probar que --apply/--export abortan sin escribir nada.
fn exe_con_libreria_invalida(tmp: &TempDir) -> PathBuf {
    let dir = tmp.join("exe");
    let assets = dir.join("assets");
    fs::create_dir_all(&assets)
        .unwrap_or_else(|e| panic!("no pude crear {}: {}", assets.display(), e));
    let exe = dir.join("wow-cursors.exe");
    if fs::hard_link(BIN, &exe).is_err() {
        fs::copy(BIN, &exe).unwrap_or_else(|e| panic!("no pude copiar {}: {}", BIN, e));
    }
    fs::write(
        assets.join("library.json"),
        br#"{"version":1,"name":"rota","roles":[],"entries":[],"presets":[]}"#,
    )
    .expect("no pude escribir la library.json invalida");
    exe
}

/// Valores de HKCU\Control Panel\Cursors (nombre -> bytes), solo lectura. Se usa
/// para probar que un comando que falla en la validacion no toca el registro.
#[cfg(windows)]
fn snapshot_registro() -> BTreeMap<String, Vec<u8>> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Control Panel\\Cursors")
        .expect("no pude abrir HKCU\\Control Panel\\Cursors");
    let mut values = BTreeMap::new();
    for item in key.enum_values() {
        let (nombre, valor) = item.expect("no pude enumerar un valor del registro");
        values.insert(nombre, valor.bytes);
    }
    values
}

// ---------------------------------------------------------------------------
// 13. --restore: contrato del backup (BE-01) y de --dry-run (BE-15)
// ---------------------------------------------------------------------------

#[test]
fn restore_sin_backup_pide_force_y_no_escribe_nada() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    write_config(&appdata, &config_esquema_aplicado());
    let antes = fs::read(config_path(&appdata)).expect("no pude leer la config");

    let out = run(&["--restore"], &appdata);

    assert_eq!(
        exit_code(&out),
        2,
        "--restore sin backup deberia salir con 2 (falta --force); {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("no hay backup del esquema anterior"),
        "stderr deberia explicar que falta --force; {}",
        describe(&out)
    );
    assert_eq!(
        fs::read(config_path(&appdata)).expect("no pude releer la config"),
        antes,
        "config.json no deberia cambiar con un --restore rechazado"
    );
    assert!(
        !appdata.join("Microsoft").exists(),
        "no deberia crear la carpeta de cursores"
    );
}

#[test]
fn restore_sin_backup_dry_run_no_restaura_y_avisa() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    write_config(&appdata, &config_esquema_aplicado());
    let antes = fs::read(config_path(&appdata)).expect("no pude leer la config");

    let out = run(&["--restore", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "--restore --dry-run sin backup deberia salir con 1; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).contains("No restauraría nada sin --force"),
        "stdout deberia avisar que sin --force no restaura; {}",
        describe(&out)
    );
    assert_eq!(
        fs::read(config_path(&appdata)).expect("no pude releer la config"),
        antes,
        "el dry-run no deberia escribir la config"
    );
}

#[test]
fn restore_force_dry_run_anuncia_los_punteros_por_defecto() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    write_config(&appdata, &config_esquema_aplicado());
    let antes = fs::read(config_path(&appdata)).expect("no pude leer la config");

    let out = run(&["--restore", "--force", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--restore --force --dry-run deberia salir con 0; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains(
            "--dry-run: restauraría los punteros por defecto de Windows (no hay backup)."
        ),
        "stdout no anuncia los punteros por defecto; {}",
        describe(&out)
    );
    assert!(
        stdout.contains("--dry-run: no toqué el registro ni ningún archivo."),
        "stdout deberia aclarar que no toco nada; {}",
        describe(&out)
    );
    assert_eq!(
        fs::read(config_path(&appdata)).expect("no pude releer la config"),
        antes,
        "el dry-run no deberia escribir la config"
    );
}

#[test]
fn restore_dry_run_con_backup_completo_anuncia_los_17_roles() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let backup_dir = tmp.join("backup");
    fs::create_dir_all(&backup_dir).expect("no pude crear el directorio de backups");
    write_config(&appdata, &config_con_backup(&backup_completo(&backup_dir)));

    let out = run(&["--restore", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "un backup completo deberia poder restaurarse; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("--dry-run: restauraría 17 rol(es) desde tu backup de Windows."),
        "stdout no anuncia los 17 roles del backup; {}",
        describe(&out)
    );
    assert!(
        stdout.contains("--dry-run: no toqué el registro ni ningún archivo."),
        "stdout deberia aclarar que no toco nada; {}",
        describe(&out)
    );
}

#[test]
fn restore_dry_run_con_backup_incompleto_falla_y_nombra_el_archivo() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let backup_dir = tmp.join("backup");
    fs::create_dir_all(&backup_dir).expect("no pude crear el directorio de backups");
    let (values, faltante) = backup_con_archivo_faltante(&backup_dir, "Help");
    write_config(&appdata, &config_con_backup(&values));

    let out = run(&["--restore", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "un backup incompleto sin --force deberia salir con 1; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("No podría restaurar: el backup está incompleto, faltan 1 archivo(s)"),
        "stdout no explica que el backup esta incompleto; {}",
        describe(&out)
    );
    assert!(
        stdout.contains(&faltante),
        "stdout deberia nombrar el archivo faltante {faltante:?}; {}",
        describe(&out)
    );
}

#[test]
fn restore_force_dry_run_con_backup_incompleto_restaura_solo_los_que_existen() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let backup_dir = tmp.join("backup");
    fs::create_dir_all(&backup_dir).expect("no pude crear el directorio de backups");
    let (values, _) = backup_con_archivo_faltante(&backup_dir, "Help");
    write_config(&appdata, &config_con_backup(&values));

    let out = run(&["--restore", "--force", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--restore --force --dry-run con backup parcial deberia salir con 0; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("--dry-run: restauraría 16 rol(es) desde tu backup"),
        "stdout no anuncia los 16 roles restaurables; {}",
        describe(&out)
    );
    assert!(
        stdout.contains("sin archivo: Help"),
        "stdout deberia nombrar el rol sin archivo; {}",
        describe(&out)
    );
}

#[cfg(windows)]
#[test]
fn restore_con_backup_incompleto_aborta_sin_tocar_el_registro() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let backup_dir = tmp.join("backup");
    fs::create_dir_all(&backup_dir).expect("no pude crear el directorio de backups");
    let (values, _) = backup_con_archivo_faltante(&backup_dir, "Help");
    write_config(&appdata, &config_con_backup(&values));
    let config_antes = fs::read(config_path(&appdata)).expect("no pude leer la config");
    let registro_antes = snapshot_registro();

    let out = run(&["--restore"], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "restore real con backup incompleto deberia salir con 1; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).contains("No toqué nada"),
        "stdout deberia confirmar que no escribio nada; {}",
        describe(&out)
    );
    assert_eq!(
        snapshot_registro(),
        registro_antes,
        "el registro no deberia cambiar si el backup esta incompleto"
    );
    assert_eq!(
        fs::read(config_path(&appdata)).expect("no pude releer la config"),
        config_antes,
        "config.json no deberia cambiar si el backup esta incompleto"
    );
    assert!(
        !appdata.join("Microsoft").exists(),
        "no deberia crear la carpeta de cursores"
    );
}

#[test]
fn restore_dry_run_expande_variables_de_entorno_del_backup() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    fs::create_dir_all(&appdata).expect("no pude crear el appdata temporal");
    let backup_dir = tmp.join("backup");
    fs::create_dir_all(&backup_dir).expect("no pude crear el directorio de backups");
    let mut values = backup_completo(&backup_dir);
    let _ = archivo_de_backup(&appdata, "cursor-Help.cur");
    values.insert("Help".to_string(), "%APPDATA%\\cursor-Help.cur".to_string());
    write_config(&appdata, &config_con_backup(&values));

    let out = run(&["--restore", "--dry-run"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "con %APPDATA% expandido el backup deberia estar completo; {}",
        describe(&out)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("--dry-run: restauraría 17 rol(es) desde tu backup de Windows."),
        "stdout no trato el backup como completo; {}",
        describe(&out)
    );
    assert!(
        !stdout.contains("incompleto"),
        "no deberia decir que el backup esta incompleto; {}",
        describe(&out)
    );
}

// ---------------------------------------------------------------------------
// 14. --export: destino, determinismo y errores
// ---------------------------------------------------------------------------

#[test]
fn export_dos_veces_produce_archivos_identicos() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let primero = ruta_utf8(&tmp.join("primero"));
    let segundo = ruta_utf8(&tmp.join("segundo"));

    let out1 = run(&["--export", primero.as_str()], &appdata);
    let out2 = run(&["--export", segundo.as_str()], &appdata);
    assert_eq!(
        exit_code(&out1),
        0,
        "el primer --export deberia salir con 0; {}",
        describe(&out1)
    );
    assert_eq!(
        exit_code(&out2),
        0,
        "el segundo --export deberia salir con 0; {}",
        describe(&out2)
    );

    let archivos1 = regular_files(Path::new(&primero));
    let archivos2 = regular_files(Path::new(&segundo));
    assert_eq!(
        archivos1.len(),
        17,
        "el primer export deberia escribir 17 archivos: {:?}",
        names(&archivos1)
    );
    assert_eq!(
        names(&archivos1),
        names(&archivos2),
        "los dos exports deberian escribir los mismos nombres"
    );
    for (uno, dos) in archivos1.iter().zip(archivos2.iter()) {
        let bytes_uno =
            fs::read(uno).unwrap_or_else(|e| panic!("no pude leer {}: {}", uno.display(), e));
        let bytes_dos =
            fs::read(dos).unwrap_or_else(|e| panic!("no pude leer {}: {}", dos.display(), e));
        assert_eq!(
            bytes_uno,
            bytes_dos,
            "{} no es byte a byte igual a {}",
            uno.display(),
            dos.display()
        );
    }
}

#[test]
fn export_acepta_un_destino_con_espacios_y_acentos() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let destino = tmp.join("carpeta con espacios").join("ñandú");
    let destino_str = ruta_utf8(&destino);

    let out = run(&["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--export deberia aceptar rutas con espacios y acentos; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).contains("Exportados 17 cursores"),
        "stdout no confirma los 17 cursores; {}",
        describe(&out)
    );
    assert_eq!(
        regular_files(&destino).len(),
        17,
        "deberia escribir los 17 cursores en {}",
        destino.display()
    );
}

#[test]
fn export_no_escribe_config_ni_cursores_del_sistema() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let destino = tmp.join("salida");
    let destino_str = ruta_utf8(&destino);

    let out = run(&["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--export deberia salir con 0; {}",
        describe(&out)
    );
    assert_eq!(
        regular_files(&destino).len(),
        17,
        "deberia exportar los 17 cursores"
    );
    assert!(
        !config_path(&appdata).exists(),
        "--export no deberia crear config.json"
    );
    assert!(
        !appdata.join("Microsoft").exists(),
        "--export no deberia crear la carpeta de cursores del sistema"
    );
}

#[test]
fn export_conserva_los_archivos_ajenos_del_destino() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let destino = tmp.join("salida");
    fs::create_dir_all(&destino).expect("no pude crear el destino");
    let ajeno = destino.join("nota.txt");
    fs::write(&ajeno, b"no me borres").expect("no pude escribir el archivo ajeno");
    let destino_str = ruta_utf8(&destino);

    let out = run(&["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--export sobre una carpeta existente deberia salir con 0; {}",
        describe(&out)
    );
    assert_eq!(
        fs::read(&ajeno).expect("no pude releer el archivo ajeno"),
        b"no me borres",
        "--export no deberia tocar archivos ajenos"
    );
    let cursores = regular_files(&destino)
        .iter()
        .filter(|path| matches!(ext_lower(path).as_str(), "cur" | "ani"))
        .count();
    assert_eq!(
        cursores, 17,
        "deberia escribir los 17 cursores junto al archivo ajeno"
    );
}

#[test]
fn export_con_libreria_invalida_falla_sin_crear_el_destino() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let exe = exe_con_libreria_invalida(&tmp);
    let destino = tmp.join("salida");
    let destino_str = ruta_utf8(&destino);

    let out = run_bin(&exe, &["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "--export con libreria invalida deberia salir con 1; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("la biblioteca no es válida"),
        "stderr deberia explicar que la libreria no es valida; {}",
        describe(&out)
    );
    assert!(
        !destino.exists(),
        "no deberia crear la carpeta destino si la libreria no es valida"
    );
}

#[test]
fn export_sobrevive_a_una_config_corrupta_y_la_archiva() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let cfg = config_path(&appdata);
    fs::create_dir_all(cfg.parent().expect("config sin padre"))
        .expect("no pude crear el directorio de config");
    let corrupta = b"{ roto".to_vec();
    fs::write(&cfg, &corrupta).expect("no pude escribir la config corrupta");
    let destino = tmp.join("salida");
    let destino_str = ruta_utf8(&destino);

    let out = run(&["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--export deberia tolerar una config corrupta; {}",
        describe(&out)
    );
    assert_eq!(
        regular_files(&destino).len(),
        17,
        "deberia exportar los 17 cursores igual"
    );
    assert!(!cfg.exists(), "la config corrupta deberia archivarse");
    assert_eq!(
        fs::read(cfg.with_extension("json.bad")).expect("no pude leer la config archivada"),
        corrupta,
        "el archivo archivado deberia conservar los bytes originales"
    );
}

#[test]
fn export_con_un_import_invalido_falla_sin_crear_el_destino() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    write_config(
        &appdata,
        &serde_json::json!({
            "schema_version": 2,
            "assign": { "Arrow": "importado-roto" },
            "custom_entries": [{ "id": "importado-roto", "frames": ["user/no-existe.png"] }]
        }),
    );
    let destino = tmp.join("salida");
    let destino_str = ruta_utf8(&destino);

    let out = run(&["--export", destino_str.as_str()], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "un import con frames faltantes deberia hacer fallar --export; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("no encontre el frame"),
        "stderr deberia nombrar el frame faltante; {}",
        describe(&out)
    );
    assert!(
        !destino.exists(),
        "no deberia crear la carpeta destino con un import invalido"
    );
}

// ---------------------------------------------------------------------------
// 15. --apply: un fallo de validacion no toca el registro (BE-15)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn apply_con_libreria_invalida_no_toca_el_registro() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let exe = exe_con_libreria_invalida(&tmp);
    let registro_antes = snapshot_registro();

    let out = run_bin(&exe, &["--apply"], &appdata);

    assert_eq!(
        exit_code(&out),
        1,
        "--apply con libreria invalida deberia salir con 1; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("la biblioteca no es válida"),
        "stderr deberia explicar el problema; {}",
        describe(&out)
    );
    assert_eq!(
        snapshot_registro(),
        registro_antes,
        "el registro no deberia cambiar con un --apply que fallo en la validacion"
    );
    assert!(
        !config_path(&appdata).exists(),
        "un --apply fallido no deberia crear config.json"
    );
    assert!(
        !appdata.join("Microsoft").exists(),
        "un --apply fallido no deberia crear la carpeta de cursores"
    );
}

// ---------------------------------------------------------------------------
// 16. --list: estados por rol y tolerancia a configs raras
// ---------------------------------------------------------------------------

#[test]
fn list_muestra_un_estado_valido_en_cada_rol() {
    let tmp = TempDir::new();
    let out = run(&["--list"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia salir con 0; {}",
        describe(&out)
    );

    let stdout = stdout_of(&out);
    let library = library_info();
    for role in &library.roles {
        let fila = stdout
            .lines()
            .find(|linea| linea.split_whitespace().next() == Some(role.id.as_str()))
            .unwrap_or_else(|| {
                panic!("--list no muestra el rol {:?}; {}", role.id, describe(&out))
            });
        let fila = fila.trim_end();
        assert!(
            fila.ends_with("activo")
                || fila.ends_with("pendiente")
                || fila.ends_with("sin instalar"),
            "la fila del rol {:?} no termina en un estado conocido: {:?}",
            role.id,
            fila
        );
    }
}

#[test]
fn list_rescata_una_config_con_tipos_equivocados_y_archiva_el_original() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let cfg = config_path(&appdata);
    fs::create_dir_all(cfg.parent().expect("config sin padre"))
        .expect("no pude crear el directorio de config");
    let corrupta =
        br#"{"schema_version":"dos","assign":{"Arrow":5},"backup":7,"last_applied":42}"#.to_vec();
    fs::write(&cfg, &corrupta).expect("no pude escribir la config con tipos equivocados");

    let out = run(&["--list"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia tolerar una config con tipos equivocados; {}",
        describe(&out)
    );
    assert!(
        stdout_of(&out).contains("CURSOR ASIGNADO"),
        "--list deberia imprimir la tabla igual; {}",
        describe(&out)
    );
    assert!(!cfg.exists(), "la config invalida deberia archivarse");
    assert_eq!(
        fs::read(cfg.with_extension("json.bad")).expect("no pude leer la config archivada"),
        corrupta,
        "el archivo archivado deberia conservar los bytes originales"
    );
}

#[test]
fn dos_configs_corruptas_seguidas_no_pisan_el_archivo_archivado() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let cfg = config_path(&appdata);
    fs::create_dir_all(cfg.parent().expect("config sin padre"))
        .expect("no pude crear el directorio de config");
    let primera = b"{ roto".to_vec();
    let segunda = b"{ tambien roto".to_vec();

    fs::write(&cfg, &primera).expect("no pude escribir la primera config corrupta");
    let out1 = run(&["--list"], &appdata);
    assert_eq!(
        exit_code(&out1),
        0,
        "la primera corrida deberia tolerar la config corrupta; {}",
        describe(&out1)
    );

    fs::write(&cfg, &segunda).expect("no pude escribir la segunda config corrupta");
    let out2 = run(&["--list"], &appdata);
    assert_eq!(
        exit_code(&out2),
        0,
        "la segunda corrida deberia tolerar la config corrupta; {}",
        describe(&out2)
    );

    assert_eq!(
        fs::read(cfg.with_extension("json.bad")).expect("falta config.json.bad"),
        primera,
        "config.json.bad deberia conservar la primera config"
    );
    assert_eq!(
        fs::read(cfg.with_extension("json.bad.1")).expect("falta config.json.bad.1"),
        segunda,
        "config.json.bad.1 deberia conservar la segunda config"
    );
}

#[test]
fn una_config_vieja_pero_valida_no_se_reescribe_ni_se_archiva() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let library = library_info();
    let assign: BTreeMap<String, String> = library
        .roles
        .iter()
        .map(|role| (role.id.clone(), role.default.clone()))
        .collect();
    write_config(&appdata, &serde_json::json!({ "assign": assign }));
    let antes = fs::read(config_path(&appdata)).expect("no pude leer la config");

    let out = run(&["--list"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia aceptar una config vieja sin schema_version; {}",
        describe(&out)
    );
    assert_eq!(
        fs::read(config_path(&appdata)).expect("no pude releer la config"),
        antes,
        "migrar en memoria no deberia reescribir config.json"
    );
    assert!(
        !config_path(&appdata).with_extension("json.bad").exists(),
        "una config vieja pero valida no es corrupcion"
    );
}

#[test]
fn list_muestra_una_entrada_importada_asignada() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    write_config(
        &appdata,
        &serde_json::json!({
            "schema_version": 2,
            "assign": { "Arrow": "mi-cursor" },
            "custom_entries": [{ "id": "mi-cursor", "frames": ["user/no-existe.png"] }]
        }),
    );

    let out = run(&["--list"], &appdata);

    assert_eq!(
        exit_code(&out),
        0,
        "--list deberia aceptar una entrada custom importada; {}",
        describe(&out)
    );
    let fila = stdout_of(&out)
        .lines()
        .find(|linea| linea.split_whitespace().next() == Some("Arrow"))
        .unwrap_or_else(|| panic!("--list no muestra el rol Arrow; {}", describe(&out)))
        .to_string();
    assert!(
        fila.contains("mi-cursor"),
        "la fila de Arrow deberia mostrar la entrada importada, no {fila:?}"
    );
}

// ---------------------------------------------------------------------------
// 17. --help: la documentacion y la ayuda no se desincronizan
// ---------------------------------------------------------------------------

#[test]
fn la_ayuda_coincide_con_el_bloque_de_uso_de_la_documentacion() {
    let tmp = TempDir::new();
    let out = run(&["--help"], &tmp.join("appdata"));
    assert_eq!(
        exit_code(&out),
        0,
        "--help deberia salir con 0; {}",
        describe(&out)
    );

    let doc = read_manifest_file("../docs/USAGE.md");
    let lineas: Vec<&str> = doc.lines().collect();
    let inicio = lineas
        .iter()
        .position(|linea| linea.trim() == "## Línea de comandos")
        .unwrap_or_else(|| panic!("docs/USAGE.md no tiene la seccion de linea de comandos"));
    let cerca = "```";
    let bloque: Vec<&str> = lineas[inicio..]
        .iter()
        .skip_while(|linea| !linea.trim_start().starts_with(cerca))
        .skip(1)
        .take_while(|linea| !linea.trim_start().starts_with(cerca))
        .map(|linea| linea.trim_end())
        .filter(|linea| !linea.is_empty())
        .collect();
    assert!(
        bloque.len() >= 10,
        "esperaba el bloque de uso documentado con al menos 10 lineas; encontre {:?}",
        bloque
    );

    let stdout = stdout_of(&out);
    for linea in &bloque {
        assert!(
            stdout.contains(linea),
            "--help no muestra la linea documentada {linea:?}; {}",
            describe(&out)
        );
    }
}

// ---------------------------------------------------------------------------
// 18. --screenshot: el parser falla antes de abrir cualquier ventana
// ---------------------------------------------------------------------------

#[test]
fn screenshot_sin_ruta_es_error_de_uso() {
    let tmp = TempDir::new();
    let out = run(&["--screenshot"], &tmp.join("appdata"));

    assert_eq!(
        exit_code(&out),
        2,
        "--screenshot sin ruta deberia salir con 2; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("falta la ruta de salida de --screenshot"),
        "stderr deberia explicar que falta la ruta; {}",
        describe(&out)
    );
}

#[test]
fn screenshot_con_tamanos_invalidos_es_error_de_uso_sin_abrir_ventana() {
    let tmp = TempDir::new();
    let appdata = tmp.join("appdata");
    let png = tmp.join("captura.png");
    let png_str = ruta_utf8(&png);
    let casos: &[(&str, &str)] = &[
        ("nope", "tamaño inválido"),
        ("10x10", "tamaño fuera de rango"),
        ("5000x5000", "tamaño fuera de rango"),
        ("abcx100", "ancho inválido"),
        ("100xabc", "alto inválido"),
    ];

    for (tamano, esperado) in casos {
        let out = run(
            &["--screenshot", png_str.as_str(), "--size", tamano],
            &appdata,
        );
        assert_eq!(
            exit_code(&out),
            2,
            "--size {tamano:?} deberia salir con 2; {}",
            describe(&out)
        );
        assert!(
            stderr_of(&out).contains(esperado),
            "--size {tamano:?} deberia reportar {esperado:?}; {}",
            describe(&out)
        );
    }
    assert!(
        !png.exists(),
        "los errores de sintaxis no deberian escribir ningun PNG"
    );
}

// ---------------------------------------------------------------------------
// 19. --screenshot offscreen (necesita GPU/escritorio: #[ignore])
// ---------------------------------------------------------------------------

/// Firma PNG y dimensiones del IHDR, sin dependencias externas.
fn png_dimensiones(path: &Path) -> (u32, u32) {
    let data = fs::read(path).unwrap_or_else(|e| panic!("no pude leer {}: {}", path.display(), e));
    assert!(
        data.len() > 24,
        "{} es demasiado corto para ser un PNG",
        path.display()
    );
    assert_eq!(
        &data[..8],
        &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        "{} no empieza con la firma PNG",
        path.display()
    );
    assert_eq!(
        &data[12..16],
        b"IHDR",
        "{} no tiene el chunk IHDR",
        path.display()
    );
    let ancho = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let alto = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    (ancho, alto)
}

/// Lee el anuncio "captura WxH -> ..." que imprime el modo captura en stderr.
fn tamanio_anunciado(stderr: &str) -> (u32, u32) {
    let linea = stderr
        .lines()
        .find(|linea| linea.contains("captura "))
        .unwrap_or_else(|| panic!("stderr no anuncia la captura: {stderr:?}"));
    let resto = linea
        .split("captura ")
        .nth(1)
        .unwrap_or_else(|| panic!("no pude parsear el anuncio de captura: {linea:?}"));
    let dims = resto
        .split_whitespace()
        .next()
        .unwrap_or_else(|| panic!("anuncio de captura sin tamano: {linea:?}"));
    let (ancho, alto) = dims
        .split_once('x')
        .unwrap_or_else(|| panic!("tamano de captura inesperado: {dims:?}"));
    (
        ancho
            .parse()
            .unwrap_or_else(|e| panic!("ancho de captura invalido {ancho:?}: {e}")),
        alto.parse()
            .unwrap_or_else(|e| panic!("alto de captura invalido {alto:?}: {e}")),
    )
}

/// Corre --screenshot con el tamano pedido y valida PNG, firma y proporcion.
fn verificar_captura(tmp: &TempDir, tamano: &str) {
    let appdata = tmp.join("appdata");
    let png = tmp.join(&format!("captura-{tamano}.png"));
    let png_str = ruta_utf8(&png);

    let out = run(
        &["--screenshot", png_str.as_str(), "--size", tamano],
        &appdata,
    );
    assert_eq!(
        exit_code(&out),
        0,
        "--screenshot {tamano} deberia salir con 0; {}",
        describe(&out)
    );
    assert!(png.is_file(), "no se creo {}", png.display());

    let (ancho, alto) = png_dimensiones(&png);
    let (anunciado_ancho, anunciado_alto) = tamanio_anunciado(&stderr_of(&out));
    assert_eq!(
        (ancho, alto),
        (anunciado_ancho, anunciado_alto),
        "el PNG {tamano} no coincide con el tamano anunciado en stderr"
    );

    let (pedido_ancho, pedido_alto) = tamano.split_once('x').expect("tamano de test WxH");
    let pedido_ancho: f64 = pedido_ancho.parse().expect("ancho de test numerico");
    let pedido_alto: f64 = pedido_alto.parse().expect("alto de test numerico");
    let proporcion = f64::from(ancho) / f64::from(alto);
    let esperada = pedido_ancho / pedido_alto;
    assert!(
        (proporcion - esperada).abs() < 0.01,
        "el PNG {tamano} no respeta la proporcion pedida ({proporcion} vs {esperada})"
    );
}

#[test]
#[ignore = "captura offscreen: necesita GPU/escritorio; correr con --ignored"]
fn screenshot_1280x800_genera_un_png_valido_fuera_de_pantalla() {
    let tmp = TempDir::new();
    verificar_captura(&tmp, "1280x800");
}

#[test]
#[ignore = "captura offscreen: necesita GPU/escritorio; correr con --ignored"]
fn screenshot_960x640_genera_un_png_valido_fuera_de_pantalla() {
    let tmp = TempDir::new();
    verificar_captura(&tmp, "960x640");
}

#[test]
#[ignore = "captura offscreen: necesita GPU/escritorio; correr con --ignored"]
fn screenshot_860x540_genera_un_png_valido_fuera_de_pantalla() {
    let tmp = TempDir::new();
    verificar_captura(&tmp, "860x540");
}

// ---------------------------------------------------------------------------
// 20. BE-14: el CLI es estricto con los argumentos de mas
// ---------------------------------------------------------------------------

#[test]
fn version_con_un_argumento_de_mas_deberia_ser_error_de_uso() {
    let tmp = TempDir::new();
    let out = run(&["--version", "basura"], &tmp.join("appdata"));

    assert_eq!(
        exit_code(&out),
        2,
        "--version con un argumento de mas deberia salir con 2; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("argumento desconocido"),
        "stderr deberia senalar el argumento de mas; {}",
        describe(&out)
    );
}

#[test]
fn list_con_un_argumento_de_mas_deberia_ser_error_de_uso() {
    let tmp = TempDir::new();
    let out = run(&["--list", "basura"], &tmp.join("appdata"));

    assert_eq!(
        exit_code(&out),
        2,
        "--list con un argumento de mas deberia salir con 2; {}",
        describe(&out)
    );
    assert!(
        stderr_of(&out).contains("argumento desconocido"),
        "stderr deberia senalar el argumento de mas; {}",
        describe(&out)
    );
}
