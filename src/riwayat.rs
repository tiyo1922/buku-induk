//! Riwayat perubahan yang disimpan ke file Excel. Disimpan di folder data aplikasi
//! (`riwayat-perubahan.json`), hanya di komputer ini.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catatan {
    /// "2026-12-19 19:40:12" — sama untuk semua perubahan dalam satu kali simpan.
    pub waktu: String,
    /// Nama file Excel yang diubah.
    pub file: String,
    /// Id anak (nipd:..., nik:..., nama:...).
    pub id: String,
    pub nama: String,
    pub kolom: String,
    /// Kunci kolom di aplikasi (kosong pada catatan lama; dicari lewat judul kolom).
    pub kunci: String,
    pub lama: String,
    pub baru: String,
    /// Lokasi salinan file sebelum diubah.
    pub salinan: String,
}

pub fn lokasi() -> PathBuf {
    match std::env::var_os("BUKU_INDUK_RIWAYAT") {
        Some(p) => PathBuf::from(p),
        None => crate::foto::folder().parent().map(|p| p.to_path_buf()).unwrap_or_default().join("riwayat-perubahan.json"),
    }
}

/// Semua catatan, terlama dulu.
pub fn baca() -> Vec<Catatan> {
    std::fs::read_to_string(lokasi()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn tulis(semua: &[Catatan]) -> Result<(), String> {
    let p = lokasi();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(semua).map_err(|e| e.to_string())?;
    let sementara = p.with_extension("json.sementara");
    std::fs::write(&sementara, json).map_err(|e| format!("Riwayat gagal disimpan: {e}"))?;
    std::fs::rename(&sementara, &p).map_err(|e| format!("Riwayat gagal disimpan: {e}"))
}

/// Tambahkan catatan baru di akhir.
pub fn tambah(baru: Vec<Catatan>) -> Result<(), String> {
    let mut semua = baca();
    semua.extend(baru);
    tulis(&semua)
}

/// Gabungkan catatan dari cadangan (yang sudah ada tidak digandakan). Mengembalikan jumlah yang ditambahkan.
pub fn gabung(lain: Vec<Catatan>) -> Result<usize, String> {
    let mut semua = baca();
    let awal = semua.len();
    for c in lain {
        if !semua.contains(&c) {
            semua.push(c);
        }
    }
    semua.sort_by(|a, b| a.waktu.cmp(&b.waktu));
    let n = semua.len() - awal;
    tulis(&semua)?;
    Ok(n)
}

/// Riwayat sebagai teks CSV (pemisah ;) agar mudah dibuka di Excel.
pub fn ke_csv(daftar: &[Catatan]) -> String {
    let sel = |s: &str| format!("\"{}\"", s.replace('"', "\"\"").replace(['\n', '\r'], " "));
    let mut out = String::from("\u{feff}Waktu;File;Nama anak;Kolom;Sebelum;Sesudah\r\n");
    for c in daftar {
        out.push_str(&[&c.waktu, &c.file, &c.nama, &c.kolom, &c.lama, &c.baru].map(|x| sel(x)).join(";"));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn simpan_baca_gabung() {
        let f = std::env::temp_dir().join(format!("uji-riwayat-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        // SAFETY: hanya tes ini yang memakai variabel ini.
        unsafe { std::env::set_var("BUKU_INDUK_RIWAYAT", &f) };
        let c = |w: &str, b: &str| Catatan { waktu: w.into(), nama: "Budi".into(), kolom: "JK".into(), lama: "L".into(), baru: b.into(), ..Default::default() };
        tambah(vec![c("2026-01-02 10:00:00", "P")]).unwrap();
        tambah(vec![c("2026-01-03 10:00:00", "L")]).unwrap();
        assert_eq!(baca().len(), 2);
        assert_eq!(gabung(vec![c("2026-01-01 09:00:00", "X"), c("2026-01-02 10:00:00", "P")]).unwrap(), 1);
        let semua = baca();
        assert_eq!(semua.len(), 3);
        assert_eq!(semua[0].baru, "X", "urut waktu");
        assert!(ke_csv(&semua).contains("\"Budi\";\"JK\";\"L\";\"P\""));
        unsafe { std::env::remove_var("BUKU_INDUK_RIWAYAT") };
        let _ = std::fs::remove_file(&f);
    }
}
