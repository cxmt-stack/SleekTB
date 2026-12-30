//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "SleekTB")
        .set("FileDescription", "SleekTB")
        .set("CompanyName", "Comet")
        .set("OriginalFilename", "SleekTB.exe")
        .set("InternalName", "SleekTB")
        .set("LegalCopyright", "Comet, based on Smooth by its contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
