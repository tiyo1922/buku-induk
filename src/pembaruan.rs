//! Pembaruan aplikasi dari GitHub Releases, langsung dari dalam aplikasi.
//!
//! Alur: periksa rilis terbaru → unduh file untuk sistem ini → cocokkan sidik jari SHA-256
//! → siapkan di sebelah aplikasi lama → tukar saat aplikasi ditutup, lalu buka lagi.
//!
//! Yang dikirim ke GitHub hanya permintaan "versi terbaru apa?". Tidak ada data anak/sekolah yang dikirim.
//! Unduhan memakai `curl` bawaan sistem (macOS, dan Windows 10 ke atas), jadi ikut pengaturan
//! jaringan & sertifikat komputer.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use serde::Deserialize;

/// Versi yang sedang terpasang (dari Cargo.toml).
pub const VERSI: &str = env!("CARGO_PKG_VERSION");

/// Repositori GitHub tempat rilis diterbitkan, "pemilik/nama".
/// Bisa juga diatur saat build: `BUKU_INDUK_REPO=pemilik/nama cargo build --release`.
pub const REPO: &str = match option_env!("BUKU_INDUK_REPO") {
    Some(r) => r,
    None => "tiyo1922/buku-induk",
};

/// Sumber pembaruan sudah diisi dengan repositori sungguhan.
pub fn repo_siap() -> bool {
    !REPO.starts_with("PEMILIK/") && REPO.contains('/')
}

/// Nama file rilis untuk sistem ini (harus sama dengan yang dibuat GitHub Actions).
pub fn nama_aset() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("BukuInduk-macos.zip")
    } else if cfg!(windows) {
        Some("BukuInduk-windows-x64.zip")
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub struct Rilis {
    pub versi: semver::Version,
    pub judul: String,
    pub catatan: String,
    pub tanggal: String,
    pub url: String,
    pub ukuran: u64,
    pub sha256: String,
}

#[derive(Deserialize)]
struct RilisGh {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AsetGh>,
}

#[derive(Deserialize)]
struct AsetGh {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    /// GitHub mengisi "sha256:<hex>" untuk aset yang diunggah.
    #[serde(default)]
    digest: Option<String>,
}

fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.args(["-fsSL", "--retry", "2", "-A"]).arg(format!("BukuInduk/{VERSI}"));
    c
}

fn ambil_teks(url: &str) -> Result<String, String> {
    let o = curl()
        .args(["--max-time", "20", "-H", "Accept: application/vnd.github+json", url])
        .output()
        .map_err(|e| format!("Tidak bisa menghubungi internet: {e}"))?;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr);
        return Err(if e.contains("404") {
            "Belum ada rilis di GitHub.".into()
        } else if e.contains("Could not resolve") || e.contains("resolve host") {
            "Tidak ada koneksi internet.".into()
        } else {
            format!("Gagal memeriksa pembaruan. {}", e.trim())
        });
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Ubah "v1.2.3" menjadi versi.
fn versi_dari_tag(tag: &str) -> Option<semver::Version> {
    semver::Version::parse(tag.trim().trim_start_matches(['v', 'V'])).ok()
}

/// Baca jawaban GitHub. `Ok(None)` = sudah versi terbaru.
fn olah_rilis(json: &str, versi_kini: &semver::Version, nama: &str) -> Result<Option<(Rilis, Option<String>)>, String> {
    let r: RilisGh = serde_json::from_str(json).map_err(|e| format!("Jawaban GitHub tidak dikenali: {e}"))?;
    if r.draft || r.prerelease {
        return Ok(None);
    }
    let Some(versi) = versi_dari_tag(&r.tag_name) else { return Err(format!("Nomor versi rilis tidak dikenali: {}", r.tag_name)) };
    if versi <= *versi_kini {
        return Ok(None);
    }
    let aset = r
        .assets
        .iter()
        .find(|a| a.name == nama)
        .ok_or_else(|| format!("Versi {versi} sudah ada, tetapi file untuk komputer ini ({nama}) belum diunggah."))?;
    let sha_digest = aset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(|s| s.to_ascii_lowercase());
    // Cadangan: file "<nama>.sha256" di rilis yang sama.
    let url_sha = r.assets.iter().find(|a| a.name == format!("{nama}.sha256")).map(|a| a.browser_download_url.clone());
    let rilis = Rilis {
        judul: r.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Versi {versi}")),
        versi,
        catatan: r.body.unwrap_or_default().replace("\r\n", "\n").trim().to_string(),
        tanggal: r.published_at.unwrap_or_default().chars().take(10).collect(),
        url: aset.browser_download_url.clone(),
        ukuran: aset.size,
        sha256: sha_digest.unwrap_or_default(),
    };
    Ok(Some((rilis, url_sha)))
}

/// Periksa rilis terbaru di GitHub.
pub fn periksa() -> Result<Option<Rilis>, String> {
    if !repo_siap() {
        return Err("Alamat GitHub untuk pembaruan belum diatur di aplikasi ini.".into());
    }
    let nama = nama_aset().ok_or("Pembaruan otomatis belum tersedia untuk sistem ini.")?;
    // BUKU_INDUK_RILIS_URL hanya untuk menguji alur pembaruan tanpa GitHub.
    let url = std::env::var("BUKU_INDUK_RILIS_URL").unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"));
    let json = ambil_teks(&url)?;
    let kini = semver::Version::parse(VERSI).map_err(|e| e.to_string())?;
    let Some((mut rilis, url_sha)) = olah_rilis(&json, &kini, nama)? else { return Ok(None) };
    if rilis.sha256.is_empty() {
        if let Some(u) = url_sha {
            rilis.sha256 = ambil_teks(&u)?.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
        }
    }
    if rilis.sha256.len() != 64 {
        return Err("Rilis tidak punya sidik jari SHA-256, jadi tidak aman dipasang otomatis.".into());
    }
    Ok(Some(rilis))
}

fn sha256_file(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let isi = std::fs::read(p).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&isi).iter().map(|b| format!("{b:02x}")).collect())
}

// ---------------------------------------------------------------- lokasi aplikasi

/// macOS: folder aplikasi (.app) yang sedang berjalan (CLIRA.app dari DMG atau Buku Induk.app dari zip).
fn bundel_kini() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundel = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("Pembaruan hanya bisa dipasang dari aplikasi CLIRA yang terpasang (.app).")?
        .to_path_buf();
    if bundel.to_string_lossy().contains("/AppTranslocation/") {
        return Err("Pindahkan CLIRA ke folder Aplikasi (Applications) dulu, buka lagi, lalu perbarui.".into());
    }
    Ok(bundel)
}

/// Tempat menaruh versi baru sebelum ditukar (satu folder dengan aplikasi, supaya bisa langsung dipindah).
fn folder_siap() -> Result<PathBuf, String> {
    if cfg!(target_os = "macos") {
        let b = bundel_kini()?;
        Ok(b.parent().ok_or("Folder aplikasi tidak dikenali.")?.join(".Buku Induk pembaruan"))
    } else {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(exe.parent().ok_or("Folder aplikasi tidak dikenali.")?.join("pembaruan-baru"))
    }
}

fn nama_lama(asli: &Path) -> PathBuf {
    let n = asli.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    asli.with_file_name(format!(".{n}.lama"))
}

/// Hapus sisa versi lama dari pembaruan sebelumnya. Dipanggil saat aplikasi dibuka.
pub fn bersihkan() {
    let asli = if cfg!(target_os = "macos") { bundel_kini().ok() } else { std::env::current_exe().ok() };
    if let Some(a) = asli {
        let lama = nama_lama(&a);
        if lama.is_dir() {
            let _ = std::fs::remove_dir_all(&lama);
        } else if lama.exists() {
            let _ = std::fs::remove_file(&lama);
            // Baru saja diperbarui dari dalam aplikasi: samakan nomor versi di daftar aplikasi Windows.
            #[cfg(windows)]
            catat_versi_terpasang();
        }
    }
    if let Ok(f) = folder_siap() {
        let _ = std::fs::remove_dir_all(f);
    }
}

/// AppId installer Windows (windows/clira.iss). Inno Setup mendaftarkan aplikasi di kunci ini.
#[cfg(windows)]
const KUNCI_UNINSTALL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8BCEB53A-64D8-437C-9601-2A245C276ADB}_is1";

/// Perbarui "DisplayVersion" di Settings → Apps bila CLIRA dipasang lewat installer
/// (versi portabel dari zip tidak punya kunci ini, jadi tidak diubah apa-apa).
#[cfg(windows)]
fn catat_versi_terpasang() {
    use std::os::windows::process::CommandExt;
    let reg = |args: &[&str]| Command::new("reg").args(args).creation_flags(0x0800_0000).output().map(|o| o.status.success()).unwrap_or(false);
    if reg(&["query", KUNCI_UNINSTALL]) {
        let versi = env!("CARGO_PKG_VERSION");
        reg(&["add", KUNCI_UNINSTALL, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", versi, "/f"]);
        reg(&["add", KUNCI_UNINSTALL, "/v", "DisplayName", "/t", "REG_SZ", "/d", "CLIRA — Buku Induk Anak Didik", "/f"]);
    }
}

/// Bongkar zip ke `tujuan`, kembalikan berkas pengganti (Buku Induk.app / .exe).
fn bongkar(zip: &Path, tujuan: &Path) -> Result<PathBuf, String> {
    let _ = std::fs::remove_dir_all(tujuan);
    std::fs::create_dir_all(tujuan).map_err(|e| format!("Folder aplikasi tidak bisa ditulisi: {e}"))?;
    if cfg!(target_os = "macos") {
        // ditto menjaga izin berkas & tanda tangan aplikasi.
        let o = Command::new("ditto").arg("-x").arg("-k").arg(zip).arg(tujuan).output().map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(format!("File pembaruan rusak: {}", String::from_utf8_lossy(&o.stderr).trim()));
        }
        let app = std::fs::read_dir(tujuan)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .ok_or("Isi file pembaruan tidak berisi aplikasi.")?;
        if !app.join("Contents/MacOS/buku_induk").is_file() {
            return Err("Isi file pembaruan tidak lengkap.".into());
        }
        Ok(app)
    } else {
        let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
        let mut arsip = zip::ZipArchive::new(f).map_err(|e| format!("File pembaruan rusak: {e}"))?;
        let mut exe = None;
        for i in 0..arsip.len() {
            let mut isi = arsip.by_index(i).map_err(|e| e.to_string())?;
            let Some(nama) = isi.enclosed_name() else { continue };
            if !isi.is_file() || nama.extension().is_none_or(|e| e != "exe") {
                continue;
            }
            let keluar = tujuan.join(nama.file_name().unwrap_or_default());
            let mut out = std::fs::File::create(&keluar).map_err(|e| e.to_string())?;
            std::io::copy(&mut isi, &mut out).map_err(|e| e.to_string())?;
            exe = Some(keluar);
        }
        exe.ok_or_else(|| "Isi file pembaruan tidak berisi aplikasi.".into())
    }
}

/// Tukar aplikasi lama dengan yang baru, lalu siapkan pembukaan ulang setelah aplikasi ini ditutup.
/// Setelah fungsi ini berhasil, aplikasi harus segera ditutup.
pub fn pasang(baru: &Path) -> Result<(), String> {
    let asli = if cfg!(target_os = "macos") { bundel_kini()? } else { std::env::current_exe().map_err(|e| e.to_string())? };
    let lama = nama_lama(&asli);
    if lama.is_dir() {
        let _ = std::fs::remove_dir_all(&lama);
    } else {
        let _ = std::fs::remove_file(&lama);
    }
    // Aplikasi yang sedang berjalan boleh dipindah namanya (macOS & Windows).
    std::fs::rename(&asli, &lama).map_err(|e| format!("Aplikasi lama tidak bisa diganti: {e}. Coba tutup lalu buka lagi sebagai admin."))?;
    if let Err(e) = std::fs::rename(baru, &asli) {
        let _ = std::fs::rename(&lama, &asli); // kembalikan seperti semula
        return Err(format!("Versi baru tidak bisa dipasang: {e}"));
    }
    buka_ulang_nanti(&asli)
}

/// Jalankan proses kecil yang menunggu aplikasi ini tertutup, lalu membuka versi baru.
fn buka_ulang_nanti(asli: &Path) -> Result<(), String> {
    let pid = std::process::id();
    let jalur = asli.to_string_lossy().replace('\'', "'\\''");
    let hasil = if cfg!(windows) {
        let mut c = Command::new("powershell");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        c.args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &format!("Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Process -FilePath '{}'", asli.to_string_lossy().replace('\'', "''")),
        ])
        .spawn()
    } else {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("while kill -0 {pid} 2>/dev/null; do sleep 0.3; done; open '{jalur}'"))
            .spawn()
    };
    hasil.map(|_| ()).map_err(|e| format!("Versi baru sudah terpasang, tetapi tidak bisa dibuka otomatis ({e}). Buka aplikasinya lagi."))
}

// ---------------------------------------------------------------- keadaan untuk tampilan

pub enum Keadaan {
    Diam,
    Memeriksa,
    Terbaru,
    Ada(Rilis),
    Mengunduh(Rilis),
    /// Versi baru sudah diunduh & diperiksa; tinggal mulai ulang.
    Siap(Rilis, PathBuf),
    Gagal(String),
}

enum Pesan {
    Diperiksa(Result<Option<Rilis>, String>),
    Diunduh(Result<PathBuf, String>),
}

pub struct Pembaruan {
    pub keadaan: Keadaan,
    rx: Option<Receiver<Pesan>>,
    file_unduh: PathBuf,
    /// Pemeriksaan dimulai otomatis (tanpa ditekan): kalau gagal, diam saja.
    otomatis: bool,
}

impl Default for Pembaruan {
    fn default() -> Self {
        Self {
            keadaan: Keadaan::Diam,
            rx: None,
            file_unduh: std::env::temp_dir().join(format!("buku-induk-pembaruan-{}.zip", std::process::id())),
            otomatis: false,
        }
    }
}

impl Pembaruan {
    pub fn sibuk(&self) -> bool {
        matches!(self.keadaan, Keadaan::Memeriksa | Keadaan::Mengunduh(_))
    }

    /// Rilis baru yang tersedia (untuk ditampilkan di samping).
    pub fn rilis_baru(&self) -> Option<&Rilis> {
        match &self.keadaan {
            Keadaan::Ada(r) | Keadaan::Mengunduh(r) | Keadaan::Siap(r, _) => Some(r),
            _ => None,
        }
    }

    pub fn periksa(&mut self, ctx: &egui::Context, otomatis: bool) {
        if self.sibuk() {
            return;
        }
        self.otomatis = otomatis;
        self.keadaan = Keadaan::Memeriksa;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Pesan::Diperiksa(periksa()));
            ctx.request_repaint();
        });
    }

    pub fn unduh(&mut self, ctx: &egui::Context) {
        let Keadaan::Ada(rilis) = &self.keadaan else { return };
        let rilis = rilis.clone();
        self.keadaan = Keadaan::Mengunduh(rilis.clone());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let file = self.file_unduh.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let hasil = (|| {
                let _ = std::fs::remove_file(&file);
                let o = curl()
                    .args(["--max-time", "1800", "-o"])
                    .arg(&file)
                    .arg(&rilis.url)
                    .output()
                    .map_err(|e| format!("Tidak bisa mengunduh: {e}"))?;
                if !o.status.success() {
                    return Err(format!("Unduhan terputus. {}", String::from_utf8_lossy(&o.stderr).trim()));
                }
                let sha = sha256_file(&file)?;
                if sha != rilis.sha256 {
                    let _ = std::fs::remove_file(&file);
                    return Err("File yang diunduh tidak cocok dengan sidik jarinya (mungkin rusak). Coba unduh lagi.".into());
                }
                let baru = bongkar(&file, &folder_siap()?);
                let _ = std::fs::remove_file(&file);
                baru
            })();
            let _ = tx.send(Pesan::Diunduh(hasil));
            ctx.request_repaint();
        });
    }

    /// Bagian yang sudah terunduh (0..1).
    pub fn kemajuan(&self) -> f32 {
        let Keadaan::Mengunduh(r) = &self.keadaan else { return 0.0 };
        let n = std::fs::metadata(&self.file_unduh).map(|m| m.len()).unwrap_or(0);
        if r.ukuran == 0 { 0.0 } else { (n as f32 / r.ukuran as f32).clamp(0.0, 1.0) }
    }

    pub fn batal(&mut self) {
        if let Keadaan::Ada(_) = self.keadaan {
            self.keadaan = Keadaan::Diam;
        }
    }

    /// Dipanggil setiap gambar: ambil hasil dari proses latar belakang.
    pub fn perbarui(&mut self, ctx: &egui::Context) {
        if matches!(self.keadaan, Keadaan::Mengunduh(_)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let Some(rx) = &self.rx else { return };
        let Ok(p) = rx.try_recv() else { return };
        self.rx = None;
        self.keadaan = match (p, std::mem::replace(&mut self.keadaan, Keadaan::Diam)) {
            (Pesan::Diperiksa(Ok(Some(r))), _) => Keadaan::Ada(r),
            (Pesan::Diperiksa(Ok(None)), _) => Keadaan::Terbaru,
            (Pesan::Diperiksa(Err(_)), _) if self.otomatis => Keadaan::Diam,
            (Pesan::Diperiksa(Err(e)), _) => Keadaan::Gagal(e),
            (Pesan::Diunduh(Ok(app)), Keadaan::Mengunduh(r)) => Keadaan::Siap(r, app),
            (Pesan::Diunduh(Ok(_)), k) => k,
            (Pesan::Diunduh(Err(e)), _) => Keadaan::Gagal(e),
        };
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const CONTOH: &str = r#"{
        "tag_name": "v0.2.0", "name": "Cetak langsung", "body": "- Cetak ke printer\r\n- Pembaruan otomatis",
        "draft": false, "prerelease": false, "published_at": "2026-12-20T03:00:00Z",
        "assets": [
            {"name": "BukuInduk-macos.zip", "browser_download_url": "https://github.com/a/b/releases/download/v0.2.0/BukuInduk-macos.zip",
             "size": 9000000, "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
            {"name": "BukuInduk-windows-x64.zip", "browser_download_url": "https://x/w.zip", "size": 8000000}
        ]
    }"#;

    #[test]
    fn rilis_lebih_baru() {
        let kini = semver::Version::parse("0.1.0").unwrap();
        let (r, _) = olah_rilis(CONTOH, &kini, "BukuInduk-macos.zip").unwrap().unwrap();
        assert_eq!(r.versi.to_string(), "0.2.0");
        assert_eq!(r.judul, "Cetak langsung");
        assert_eq!(r.tanggal, "2026-12-20");
        assert_eq!(r.ukuran, 9_000_000);
        assert!(r.sha256.starts_with("abcdef"));
        assert_eq!(r.catatan, "- Cetak ke printer\n- Pembaruan otomatis");
    }

    #[test]
    fn sudah_terbaru() {
        let kini = semver::Version::parse("0.2.0").unwrap();
        assert!(olah_rilis(CONTOH, &kini, "BukuInduk-macos.zip").unwrap().is_none());
        let kini = semver::Version::parse("0.10.0").unwrap();
        assert!(olah_rilis(CONTOH, &kini, "BukuInduk-macos.zip").unwrap().is_none(), "0.10 > 0.2 (bukan urutan huruf)");
    }

    #[test]
    fn aset_tidak_ada() {
        let kini = semver::Version::parse("0.1.0").unwrap();
        assert!(olah_rilis(CONTOH, &kini, "BukuInduk-linux.zip").is_err());
        // Windows tanpa digest: sha256 kosong, nanti diambil dari file .sha256
        let (r, _) = olah_rilis(CONTOH, &kini, "BukuInduk-windows-x64.zip").unwrap().unwrap();
        assert!(r.sha256.is_empty());
    }
}
