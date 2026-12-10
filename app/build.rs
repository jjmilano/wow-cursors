//! Recursos de Windows del .exe: icono, manifest (DPI Per-Monitor-V2 + long paths)
//! y VersionInfo (nombre visible, empresa, licencia). Si winresource falla, el build
//! sigue: solo pierde los recursos, no el binario.

fn main() {
    #[cfg(windows)]
    {
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
        // VersionInfo numerico: cuatro words de 16 bits (1.2.0 -> 1.2.0.0).
        let numeric = numeric_version(&version);
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app-icon.ico");
        res.set("FileDescription", "WoW Cursors");
        res.set("ProductName", "WoW Cursors");
        res.set("CompanyName", "jjmilano");
        res.set("LegalCopyright", "MIT");
        res.set("OriginalFilename", "wow-cursors.exe");
        res.set("InternalName", "wow-cursors");
        let manifest_xml = manifest(&version, &numeric);
        res.set_manifest(&manifest_xml);
        if let Err(e) = res.compile() {
            println!(
                "cargo:warning=winresource no pudo embeber icono/manifest/version: {}",
                e
            );
        }
    }
    println!("cargo:rerun-if-changed=app-icon.ico");
}

/// 1.2.0 -> "1.2.0.0"; tolera versiones con sufijo (1.2.0-beta -> 1.2.0.0).
fn numeric_version(version: &str) -> String {
    let mut parts: Vec<u64> = version
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()
        .unwrap_or("")
        .split('.')
        .filter_map(|p| p.parse::<u64>().ok())
        .take(4)
        .collect();
    while parts.len() < 4 {
        parts.push(0);
    }
    parts
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

/// Manifest de Windows: DPI Per-Monitor-V2 (la ventana se ve nitida en pantallas
/// escaladas y no la virtualiza Windows) y longPathAware (rutas largas habilitadas).
fn manifest(version: &str, numeric: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="jjmilano.wow-cursors" version="{numeric}" processorArchitecture="*"/>
  <description>WoW Cursors</description>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#,
        numeric = numeric
    )
    .replace("{version}", version)
}
