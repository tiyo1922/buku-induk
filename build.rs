//! Menanam ikon CLIRA dan keterangan program ke file .exe Windows
//! (tampil di Explorer, taskbar, dan pintasan). Di Mac/Linux tidak melakukan apa-apa.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo/clira.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/logo/clira.ico")
        .set("ProductName", "CLIRA")
        .set("FileDescription", "CLIRA — Buku Induk Anak Didik")
        .set("InternalName", "buku_induk")
        .set("OriginalFilename", "Buku Induk.exe");
    if let Err(e) = res.compile() {
        // Di GitHub Actions (rilis) harus berhasil; di komputer sendiri cukup peringatan.
        if std::env::var_os("CI").is_some() {
            panic!("Ikon .exe tidak bisa ditanam: {e}");
        }
        println!("cargo:warning=Ikon .exe tidak bisa ditanam: {e}");
    }
}
