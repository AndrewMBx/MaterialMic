// Embeds the icon and the program's details in the Windows exe. Without them the Start menu entry, a
// pin on the taskbar and the list of installed apps show a blank icon (the window's own icon is only
// made once the program runs). Other systems build nothing here.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Material Mic");
        res.set("FileDescription", "Material Mic");
        res.set("CompanyName", "AndrewMB");
        res.set("LegalCopyright", "Apache-2.0");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not stop the build; the exe then has no embedded icon.
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
