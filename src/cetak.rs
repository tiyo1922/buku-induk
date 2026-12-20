//! Membuat file-file Buku Induk dari data, pengaturan, dan pilihan siswa.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::docx::buat_dokumen;
use crate::excel::{DataExcel, Siswa};
use crate::isian::{
    ModeCetak, Pengaturan, isian_akhir, kelompok_dari_rombel, tahun_dasar, tahun_siswa, teks_tahun_ajaran, urutkan_cetak,
};
use crate::template::template_bawaan;

pub struct HasilCetak {
    pub file: Vec<PathBuf>,
    pub folder: PathBuf,
    pub jumlah_siswa: usize,
    pub kode_tak_dikenal: BTreeSet<String>,
}

pub fn nama_file_aman(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c })
        .collect();
    t.trim().trim_matches('.').to_string()
}

pub fn baca_template(p: &Pengaturan) -> Result<Vec<u8>, String> {
    if p.pakai_template_sendiri {
        let path = Path::new(&p.template_sendiri);
        if p.template_sendiri.trim().is_empty() {
            return Err("Template sendiri belum dipilih. Buka Pengaturan → Template.".into());
        }
        if path.extension().map(|e| e.to_ascii_lowercase() != "docx").unwrap_or(true) {
            return Err("Template harus berformat .docx. Buka file .doc di Word lalu Simpan Sebagai .docx.".into());
        }
        std::fs::read(path).map_err(|e| format!("Template tidak bisa dibaca ({}): {e}", path.display()))
    } else {
        Ok(template_bawaan(p.kertas))
    }
}

fn tulis(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| {
        format!(
            "Gagal menyimpan \"{}\". Jika file ini sedang terbuka di Word, tutup dulu lalu coba lagi.\n({e})",
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        )
    })
}

pub fn cetak(
    data: &DataExcel,
    p: &Pengaturan,
    ubahan: &HashMap<String, BTreeMap<String, String>>,
    terpilih: &HashSet<String>,
    folder: &Path,
) -> Result<HasilCetak, String> {
    let mut siswa: Vec<&Siswa> = data.siswa.iter().filter(|s| terpilih.contains(&s.id())).collect();
    if siswa.is_empty() {
        return Err("Belum ada siswa yang dipilih.".into());
    }
    urutkan_cetak(&mut siswa, p, tahun_dasar(p, Some(data)));
    let template = baca_template(p)?;
    std::fs::create_dir_all(folder).map_err(|e| format!("Folder hasil tidak bisa dibuat: {e}"))?;

    let dasar = tahun_dasar(p, Some(data));
    let sekolah = if p.nama_sekolah.trim().is_empty() { data.sekolah.clone() } else { p.nama_sekolah.clone() };
    let awalan = nama_file_aman(&format!("Buku Induk {}", sekolah.trim()));

    let mut hasil = HasilCetak {
        file: Vec::new(),
        folder: folder.to_path_buf(),
        jumlah_siswa: siswa.len(),
        kode_tak_dikenal: BTreeSet::new(),
    };
    let isian = |s: &Siswa| isian_akhir(s, p, data, dasar, ubahan);

    match p.mode_cetak {
        ModeCetak::SatuFile => {
            let daftar: Vec<_> = siswa.iter().map(|s| isian(s)).collect();
            let doc = buat_dokumen(&template, &daftar)?;
            let path = folder.join(format!("{awalan}.docx"));
            tulis(&path, &doc.bytes)?;
            hasil.kode_tak_dikenal.extend(doc.kode_tak_dikenal);
            hasil.file.push(path);
        }
        ModeCetak::PerKelompok => {
            // Urutan kelompok mengikuti urutan pertama muncul (A, B, ...).
            let mut grup: Vec<(String, i32, Vec<&Siswa>)> = Vec::new();
            for s in &siswa {
                let k = kelompok_dari_rombel(&s.rombel());
                let t = tahun_siswa(p, dasar, s);
                match grup.iter_mut().find(|(gk, gt, _)| *gk == k && *gt == t) {
                    Some(g) => g.2.push(s),
                    None => grup.push((k, t, vec![s])),
                }
            }
            grup.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, t, anggota) in grup {
                let daftar: Vec<_> = anggota.iter().map(|s| isian(s)).collect();
                let doc = buat_dokumen(&template, &daftar)?;
                let nama_k = if k.is_empty() { "Tanpa Kelompok".to_string() } else { format!("Kelompok {k}") };
                let path = folder.join(nama_file_aman(&format!(
                    "{awalan} - {nama_k} - {}.docx",
                    teks_tahun_ajaran(t).replace('/', "-")
                )));
                tulis(&path, &doc.bytes)?;
                hasil.kode_tak_dikenal.extend(doc.kode_tak_dikenal);
                hasil.file.push(path);
            }
        }
        ModeCetak::PerRombel => {
            // Rombel ditulis apa adanya seperti di Excel (A1, A2, B1, ...).
            let mut grup: BTreeMap<(String, i32), Vec<&Siswa>> = BTreeMap::new();
            for s in &siswa {
                grup.entry((s.rombel().trim().to_string(), tahun_siswa(p, dasar, s))).or_default().push(s);
            }
            for ((r, t), anggota) in grup {
                let daftar: Vec<_> = anggota.iter().map(|s| isian(s)).collect();
                let doc = buat_dokumen(&template, &daftar)?;
                let nama_r = if r.is_empty() { "Tanpa Rombel".to_string() } else { format!("Rombel {r}") };
                let path = folder.join(nama_file_aman(&format!(
                    "{awalan} - {nama_r} - {}.docx",
                    teks_tahun_ajaran(t).replace('/', "-")
                )));
                tulis(&path, &doc.bytes)?;
                hasil.kode_tak_dikenal.extend(doc.kode_tak_dikenal);
                hasil.file.push(path);
            }
        }
        ModeCetak::PerSiswa => {
            for s in &siswa {
                let m = isian(s);
                let doc = buat_dokumen(&template, std::slice::from_ref(&m))?;
                let path = folder.join(nama_file_aman(&format!(
                    "{} - {} - {}.docx",
                    m.get("rombel").cloned().unwrap_or_default(),
                    m.get("no_induk").cloned().unwrap_or_default(),
                    s.nama()
                )));
                tulis(&path, &doc.bytes)?;
                hasil.kode_tak_dikenal.extend(doc.kode_tak_dikenal);
                hasil.file.push(path);
            }
        }
    }
    Ok(hasil)
}

/// Baca lembar setiap anak terpilih sebagai dokumen siap gambar (untuk cetak langsung/PDF).
pub fn dokumen_cetak(
    data: &DataExcel,
    p: &Pengaturan,
    ubahan: &HashMap<String, BTreeMap<String, String>>,
    terpilih: &HashSet<String>,
) -> Result<Vec<crate::pratinjau::Dokumen>, String> {
    let mut siswa: Vec<&Siswa> = data.siswa.iter().filter(|s| terpilih.contains(&s.id())).collect();
    if siswa.is_empty() {
        return Err("Belum ada anak yang dipilih.".into());
    }
    let template = baca_template(p)?;
    let dasar = tahun_dasar(p, Some(data));
    urutkan_cetak(&mut siswa, p, dasar);
    siswa
        .iter()
        .map(|s| crate::pratinjau::baca(&template, &isian_akhir(s, p, data, dasar, ubahan)))
        .collect()
}
