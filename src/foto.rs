//! Pas foto anak (3 x 4).
//!
//! Foto hanya disimpan di komputer ini (folder data aplikasi), tidak pernah dikirim ke mana pun.
//! Saat dimasukkan, foto diputar sesuai info kamera, dipotong ke 3:4 dari tengah, lalu diperkecil
//! ke 450 x 600 piksel JPEG. Jadi lembar Word, PDF, dan pratinjau selalu memakai foto yang sama rapi.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui;

use crate::excel::{DataExcel, Siswa};

pub const LEBAR: u32 = 450;
pub const TINGGI: u32 = 600;
pub const EKSTENSI: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp"];

/// Folder penyimpanan foto. `BUKU_INDUK_FOTO` dipakai untuk uji.
pub fn folder() -> PathBuf {
    if let Ok(f) = std::env::var("BUKU_INDUK_FOTO") {
        return PathBuf::from(f);
    }
    eframe::storage_dir("Buku Induk Anak Didik").unwrap_or_else(std::env::temp_dir).join("foto")
}

fn nama_berkas(id: &str) -> String {
    let n: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("{n}.jpg")
}

/// File foto anak `id`, jika sudah ada.
pub fn berkas(id: &str) -> Option<PathBuf> {
    let p = folder().join(nama_berkas(id));
    p.is_file().then_some(p)
}

pub fn gambar_didukung(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EKSTENSI.contains(&e.to_ascii_lowercase().as_str()))
}

/// Baca gambar, putar sesuai info kamera (EXIF), potong 3:4, perkecil, simpan JPEG.
pub fn olah(sumber: &Path) -> Result<Vec<u8>, String> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let nama = sumber.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let gagal = |e: image::ImageError| format!("{nama} tidak bisa dibaca sebagai foto ({e}).");
    let mut dec = ImageReader::open(sumber)
        .map_err(|e| format!("{nama} tidak bisa dibuka: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("{nama} tidak bisa dibuka: {e}"))?
        .into_decoder()
        .map_err(gagal)?;
    let arah = dec.orientation().ok();
    let mut img = DynamicImage::from_decoder(dec).map_err(gagal)?;
    if let Some(a) = arah {
        img.apply_orientation(a);
    }
    // Potong ke perbandingan 3:4 dari tengah (sedikit ke atas, supaya wajah tidak terpotong).
    let (w, h) = (img.width(), img.height());
    let (pw, ph) = if w * 4 > h * 3 { (h * 3 / 4, h) } else { (w, w * 4 / 3) };
    let x = (w - pw) / 2;
    let y = ((h - ph) as f32 * 0.3) as u32;
    let img = img.crop_imm(x, y, pw.max(1), ph.max(1)).resize_exact(LEBAR, TINGGI, image::imageops::FilterType::Lanczos3).to_rgb8();
    let mut keluar = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut keluar, 90)
        .encode_image(&img)
        .map_err(|e| format!("Foto gagal disimpan: {e}"))?;
    Ok(keluar)
}

/// Pasang foto `sumber` untuk anak `id`.
pub fn simpan(id: &str, sumber: &Path) -> Result<(), String> {
    let jpg = olah(sumber)?;
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Folder foto tidak bisa dibuat: {e}"))?;
    let tujuan = dir.join(nama_berkas(id));
    let sementara = dir.join(format!(".{}.baru", nama_berkas(id)));
    std::fs::write(&sementara, jpg).map_err(|e| format!("Foto gagal disimpan: {e}"))?;
    std::fs::rename(&sementara, &tujuan).map_err(|e| format!("Foto gagal disimpan: {e}"))
}

pub fn hapus(id: &str) {
    if let Some(p) = berkas(id) {
        let _ = std::fs::remove_file(p);
    }
}

fn rapikan(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Semua file gambar di folder (dan satu tingkat sub-folder, mis. per rombel).
fn daftar_gambar(dir: &Path, dalam: u8, keluar: &mut Vec<PathBuf>) {
    let Ok(isi) = std::fs::read_dir(dir) else { return };
    for e in isi.flatten() {
        let p = e.path();
        if p.is_dir() && dalam > 0 {
            daftar_gambar(&p, dalam - 1, keluar);
        } else if gambar_didukung(&p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            keluar.push(p);
        }
    }
}

pub struct HasilCocok {
    /// (id anak, file foto)
    pub cocok: Vec<(String, PathBuf)>,
    /// Nama file yang tidak cocok dengan anak mana pun.
    pub tidak_cocok: Vec<String>,
}

/// Cocokkan file foto di folder dengan anak, menurut nama file:
/// NISN, NIPD/No. induk, NIK, atau nama lengkap anak (huruf besar/kecil & spasi diabaikan).
pub fn cocokkan_folder(dir: &Path, data: &DataExcel) -> HasilCocok {
    let mut file = Vec::new();
    daftar_gambar(dir, 1, &mut file);
    file.sort();

    // kunci -> id anak (kunci yang dipakai lebih dari satu anak dibuang supaya tidak salah pasang)
    let mut indeks: HashMap<String, Option<String>> = HashMap::new();
    let mut tambah = |k: String, id: &str| {
        if k.len() < 3 {
            return;
        }
        indeks.entry(k).and_modify(|v| if v.as_deref() != Some(id) { *v = None }).or_insert(Some(id.to_string()));
    };
    for s in &data.siswa {
        let id = s.id();
        for k in kunci_anak(s) {
            tambah(k, &id);
        }
    }

    let mut hasil = HasilCocok { cocok: Vec::new(), tidak_cocok: Vec::new() };
    let mut sudah: HashMap<String, ()> = HashMap::new();
    for f in file {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let r = rapikan(&stem);
        let tanpa_angka: String = r.chars().filter(|c| !c.is_ascii_digit()).collect();
        let angka: Vec<String> = stem
            .split(|c: char| !c.is_ascii_digit())
            .filter(|t| t.len() >= 3)
            .map(str::to_string)
            .collect();
        let calon = std::iter::once(r.clone()).chain(angka).chain(std::iter::once(tanpa_angka));
        let id = calon.filter_map(|k| indeks.get(&k).cloned().flatten()).next();
        match id {
            Some(id) if !sudah.contains_key(&id) => {
                sudah.insert(id.clone(), ());
                hasil.cocok.push((id, f));
            }
            _ => hasil.tidak_cocok.push(f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        }
    }
    hasil
}

fn kunci_anak(s: &Siswa) -> Vec<String> {
    let mut k: Vec<String> = ["NISN", "NIPD", "NIK"].iter().map(|n| rapikan(&s.ambil(&[n]))).filter(|x| !x.is_empty()).collect();
    let nama = rapikan(&s.nama());
    if nama.len() >= 4 {
        k.push(nama);
    }
    k
}

/// Tekstur foto untuk ditampilkan (disimpan sementara; dibaca ulang jika file berubah).
pub fn tekstur(ctx: &egui::Context, path: &Path, kecil: bool) -> Option<egui::TextureHandle> {
    let waktu = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let id = egui::Id::unique(("foto", path, waktu, kecil));
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        return t;
    }
    let t = image::open(path).ok().map(|img| {
        let img = if kecil { img.resize_exact(96, 128, image::imageops::FilterType::Triangle) } else { img };
        let rgba = img.to_rgba8();
        let ukuran = [rgba.width() as usize, rgba.height() as usize];
        ctx.load_texture(
            format!("foto-{}", path.display()),
            egui::ColorImage::from_rgba_unmultiplied(ukuran, rgba.as_raw()),
            egui::TextureOptions::LINEAR,
        )
    });
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

#[cfg(test)]
mod test {
    use super::*;

    fn anak(nama: &str, nisn: &str, nipd: &str) -> Siswa {
        let mut s = Siswa::default();
        s.kolom.insert("nama".into(), nama.into());
        s.kolom.insert("nisn".into(), nisn.into());
        s.kolom.insert("nipd".into(), nipd.into());
        s
    }

    #[test]
    fn olah_dan_cocokkan() {
        let dir = std::env::temp_dir().join(format!("uji-foto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("A1")).unwrap();
        // Foto melebar 800x400 → harus jadi 450x600.
        let img = image::RgbImage::from_fn(800, 400, |x, _| image::Rgb([(x % 255) as u8, 100, 50]));
        img.save(dir.join("A1/Abdul Karim.png")).unwrap();
        img.save(dir.join("0123456789.jpg")).unwrap();
        img.save(dir.join("962 - siti.jpg")).unwrap();
        img.save(dir.join("orang lain.jpg")).unwrap();

        let jpg = olah(&dir.join("A1/Abdul Karim.png")).unwrap();
        let hasil = image::load_from_memory(&jpg).unwrap();
        assert_eq!((hasil.width(), hasil.height()), (LEBAR, TINGGI));

        let mut data = DataExcel::default();
        data.siswa = vec![anak("ABDUL KARIM", "1111111111", "901"), anak("BUDI", "0123456789", "902"), anak("SITI", "333", "962")];
        let h = cocokkan_folder(&dir, &data);
        let ids: Vec<&str> = h.cocok.iter().map(|(i, _)| i.as_str()).collect();
        assert!(ids.contains(&"nipd:901"), "nama lengkap");
        assert!(ids.contains(&"nipd:902"), "NISN");
        assert!(ids.contains(&"nipd:962"), "angka NIPD di nama file");
        assert_eq!(h.tidak_cocok, vec!["orang lain.jpg".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
