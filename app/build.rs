fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app-icon.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource no pudo embeber el icono: {}", e);
        }
    }
    println!("cargo:rerun-if-changed=app-icon.ico");
}
