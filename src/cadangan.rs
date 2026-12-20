//! Cadangkan & pulihkan data aplikasi dalam satu file .zip, untuk pindah komputer atau jaga-jaga.
//!
//! Isi file:
//!   buku-induk.json   keterangan cadangan (versi, tanggal, sekolah, jumlah)
//!   data.json         pengaturan + isian manual setiap anak
//!   foto/*.jpg        pas foto anak
//!   lembar.docx       bentuk lembar sendiri (jika dipakai)
//!   riwayat.json      riwayat perubahan yang disimpan ke Excel

use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Keterangan {
    pub aplikasi: String,
    pub versi: String,
    pub dibuat: String,
    pub sekolah: String,
    pub jumlah_foto: usize,
    pub jumlah_anak_diisi: usize,
}

pub struct IsiCadangan {
    pub keterangan: Keterangan,
    pub data_json: String,
    /// (nama file, isi JPEG)
    pub foto: Vec<(String, Vec<u8>)>,
    pub lembar: Option<Vec<u8>>,
    pub riwayat: Vec<crate::riwayat::Catatan>,
}

/// Tulis cadangan ke `tujuan`. Mengembalikan jumlah foto yang ikut dicadangkan.
pub fn simpan(tujuan: &Path, mut ket: Keterangan, data_json: &str, lembar: Option<&Path>) -> Result<usize, String> {
    let mut foto: Vec<(String, Vec<u8>)> = Vec::new();
    if let Ok(isi) = std::fs::read_dir(crate::foto::folder()) {
        for e in isi.flatten() {
            let p = e.path();
            let nama = e.file_name().to_string_lossy().into_owned();
            if p.is_file() && nama.ends_with(".jpg") && !nama.starts_with('.') {
                foto.push((nama, std::fs::read(&p).map_err(|e| format!("Foto tidak bisa dibaca: {e}"))?));
            }
        }
    }
    foto.sort_by(|a, b| a.0.cmp(&b.0));
    ket.aplikasi = "Buku Induk Anak Didik TK".into();
    ket.versi = crate::pembaruan::VERSI.into();
    ket.jumlah_foto = foto.len();

    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let kecil = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // JPEG sudah terkompresi: disimpan apa adanya supaya cepat.
    let apa_adanya = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let tulis = |z: &mut ZipWriter<Cursor<Vec<u8>>>, nama: &str, isi: &[u8], o: SimpleFileOptions| -> Result<(), String> {
        z.start_file(nama, o).map_err(|e| e.to_string())?;
        z.write_all(isi).map_err(|e| e.to_string())
    };
    let ket_json = serde_json::to_string_pretty(&ket).map_err(|e| e.to_string())?;
    tulis(&mut z, "buku-induk.json", ket_json.as_bytes(), kecil)?;
    tulis(&mut z, "data.json", data_json.as_bytes(), kecil)?;
    for (nama, isi) in &foto {
        tulis(&mut z, &format!("foto/{nama}"), isi, apa_adanya)?;
    }
    if let Some(l) = lembar.filter(|l| l.is_file()) {
        let isi = std::fs::read(l).map_err(|e| format!("Bentuk lembar tidak bisa dibaca: {e}"))?;
        tulis(&mut z, "lembar.docx", &isi, apa_adanya)?;
    }
    let riwayat = crate::riwayat::baca();
    if !riwayat.is_empty() {
        let j = serde_json::to_string_pretty(&riwayat).map_err(|e| e.to_string())?;
        tulis(&mut z, "riwayat.json", j.as_bytes(), kecil)?;
    }
    let bytes = z.finish().map_err(|e| e.to_string())?.into_inner();
    // Tulis ke file sementara dulu supaya cadangan lama tidak rusak jika gagal di tengah.
    let sementara = tujuan.with_extension("zip.sementara");
    std::fs::write(&sementara, bytes).map_err(|e| format!("Cadangan gagal disimpan: {e}"))?;
    std::fs::rename(&sementara, tujuan).map_err(|e| format!("Cadangan gagal disimpan: {e}"))?;
    Ok(foto.len())
}

/// Baca file cadangan (belum mengubah apa pun).
pub fn baca(sumber: &Path) -> Result<IsiCadangan, String> {
    let bytes = std::fs::read(sumber).map_err(|e| format!("File tidak bisa dibuka: {e}"))?;
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Ini bukan file cadangan Buku Induk.".to_string())?;
    let teks = |z: &mut ZipArchive<Cursor<Vec<u8>>>, nama: &str| -> Option<String> {
        let mut s = String::new();
        z.by_name(nama).ok()?.read_to_string(&mut s).ok()?;
        Some(s)
    };
    let ket_json = teks(&mut z, "buku-induk.json").ok_or("Ini bukan file cadangan Buku Induk.")?;
    let keterangan: Keterangan = serde_json::from_str(&ket_json).map_err(|_| "Keterangan cadangan rusak.".to_string())?;
    let data_json = teks(&mut z, "data.json").ok_or("Isi cadangan tidak lengkap (data.json).")?;
    let riwayat = teks(&mut z, "riwayat.json").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    let mut foto = Vec::new();
    let mut lembar = None;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(nama) = f.enclosed_name() else { continue };
        let mut isi = Vec::new();
        if nama.starts_with("foto") && nama.extension().is_some_and(|e| e == "jpg") {
            f.read_to_end(&mut isi).map_err(|e| e.to_string())?;
            let n = nama.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // Hanya nama file aman (huruf, angka, garis bawah).
            if n.trim_end_matches(".jpg").chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                foto.push((n, isi));
            }
        } else if nama.as_os_str() == "lembar.docx" {
            f.read_to_end(&mut isi).map_err(|e| e.to_string())?;
            lembar = Some(isi);
        }
    }
    Ok(IsiCadangan { keterangan, data_json, foto, lembar, riwayat })
}

/// Pasang semua foto dari cadangan (menimpa foto dengan nama sama). Mengembalikan jumlahnya.
pub fn pulihkan_foto(isi: &IsiCadangan) -> Result<usize, String> {
    let dir = crate::foto::folder();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Folder foto tidak bisa dibuat: {e}"))?;
    for (nama, jpg) in &isi.foto {
        std::fs::write(dir.join(nama), jpg).map_err(|e| format!("Foto gagal dipulihkan: {e}"))?;
    }
    Ok(isi.foto.len())
}

/// Simpan bentuk lembar dari cadangan ke folder data aplikasi; kembalikan lokasinya.
pub fn pulihkan_lembar(isi: &IsiCadangan) -> Option<std::path::PathBuf> {
    let l = isi.lembar.as_ref()?;
    let dir = crate::foto::folder().parent()?.to_path_buf();
    std::fs::create_dir_all(&dir).ok()?;
    let p = dir.join("bentuk-lembar-sendiri.docx");
    std::fs::write(&p, l).ok()?;
    Some(p)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn cadangkan_lalu_pulihkan() {
        let dasar = std::env::temp_dir().join(format!("uji-cadangan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dasar);
        let foto_a = dasar.join("a/foto");
        std::fs::create_dir_all(&foto_a).unwrap();
        std::fs::write(foto_a.join("nipd_962.jpg"), b"jpeg-palsu").unwrap();
        // SAFETY: tes ini satu-satunya yang mengatur variabel ini.
        unsafe { std::env::set_var("BUKU_INDUK_FOTO", &foto_a) };
        let file = dasar.join("cadangan.zip");
        let ket = Keterangan { sekolah: "TK UJI".into(), jumlah_anak_diisi: 3, ..Default::default() };
        assert_eq!(simpan(&file, ket, "{\"x\":1}", None).unwrap(), 1);

        let isi = baca(&file).unwrap();
        assert_eq!(isi.keterangan.sekolah, "TK UJI");
        assert_eq!(isi.keterangan.jumlah_foto, 1);
        assert_eq!(isi.data_json, "{\"x\":1}");

        let foto_b = dasar.join("b/foto");
        unsafe { std::env::set_var("BUKU_INDUK_FOTO", &foto_b) };
        assert_eq!(pulihkan_foto(&isi).unwrap(), 1);
        assert_eq!(std::fs::read(foto_b.join("nipd_962.jpg")).unwrap(), b"jpeg-palsu");
        unsafe { std::env::remove_var("BUKU_INDUK_FOTO") };
        assert!(baca(&foto_b.join("nipd_962.jpg")).is_err(), "file bukan cadangan ditolak");
        let _ = std::fs::remove_dir_all(&dasar);
    }
}
