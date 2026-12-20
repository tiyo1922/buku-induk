//! Logo CLIRA: ikon aplikasi (kotak teal, tanda putih) dan tanda putih saja untuk di dalam aplikasi.

pub const IKON_SVG: &[u8] = include_bytes!("../assets/logo/clira-ikon.svg");
pub const TANDA_PUTIH_SVG: &[u8] = include_bytes!("../assets/logo/clira-tanda-putih.svg");

/// Gambar SVG menjadi gambar persegi `ukuran` px (lebar SVG dipaskan).
pub fn gambar(svg: &[u8], ukuran: u32) -> Result<resvg::tiny_skia::Pixmap, String> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).map_err(|e| format!("SVG tidak terbaca: {e}"))?;
    let mut pix = resvg::tiny_skia::Pixmap::new(ukuran, ukuran).ok_or("Ukuran gambar tidak sah")?;
    let s = ukuran as f32 / tree.size().width().max(tree.size().height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pix.as_mut());
    Ok(pix)
}

/// Gambar SVG apa pun ke PNG `lebar` × `tinggi` px, dengan font aplikasi (untuk teks di dalam SVG).
/// Dipakai mac/buat-dmg.sh untuk latar jendela DMG.
pub fn svg_ke_png(svg: &[u8], lebar: u32, tinggi: u32, tujuan: &std::path::Path) -> Result<(), String> {
    let mut opsi = resvg::usvg::Options::default();
    for f in [
        &include_bytes!("../assets/font/PlusJakartaSans-Medium.ttf")[..],
        &include_bytes!("../assets/font/PlusJakartaSans-Bold.ttf")[..],
    ] {
        opsi.fontdb_mut().load_font_data(f.to_vec());
    }
    let tree = resvg::usvg::Tree::from_data(svg, &opsi).map_err(|e| format!("SVG tidak terbaca: {e}"))?;
    let mut pix = resvg::tiny_skia::Pixmap::new(lebar, tinggi).ok_or("Ukuran gambar tidak sah")?;
    let (sx, sy) = (lebar as f32 / tree.size().width(), tinggi as f32 / tree.size().height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pix.as_mut());
    std::fs::write(tujuan, pix.encode_png().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Ikon jendela (dipakai Windows/Linux di bilah judul & taskbar).
pub fn ikon_jendela() -> Option<eframe::egui::IconData> {
    let pix = gambar(IKON_SVG, 256).ok()?;
    let rgba = pix
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Some(eframe::egui::IconData { rgba, width: 256, height: 256 })
}

/// Simpan ikon sebagai PNG (dipakai mac/buat-app.sh untuk membuat .icns).
pub fn simpan_png(svg: &[u8], ukuran: u32, tujuan: &std::path::Path) -> Result<(), String> {
    let png = gambar(svg, ukuran)?.encode_png().map_err(|e| e.to_string())?;
    std::fs::write(tujuan, png).map_err(|e| e.to_string())
}

/// Isi file .ico Windows (beberapa ukuran, tiap ukuran disimpan sebagai PNG).
/// File hasilnya disimpan di `assets/logo/clira.ico` dan ditanam ke .exe oleh `build.rs`.
pub fn ico(svg: &[u8]) -> Result<Vec<u8>, String> {
    const UKURAN: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let png: Vec<Vec<u8>> = UKURAN.iter().map(|u| gambar(svg, *u)?.encode_png().map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    let mut kepala = Vec::new();
    kepala.extend_from_slice(&[0, 0, 1, 0]);
    kepala.extend_from_slice(&(UKURAN.len() as u16).to_le_bytes());
    let mut posisi = 6 + 16 * UKURAN.len() as u32;
    for (u, p) in UKURAN.iter().zip(&png) {
        let sisi = (*u % 256) as u8; // 0 berarti 256
        kepala.extend_from_slice(&[sisi, sisi, 0, 0]);
        kepala.extend_from_slice(&1u16.to_le_bytes());
        kepala.extend_from_slice(&32u16.to_le_bytes());
        kepala.extend_from_slice(&(p.len() as u32).to_le_bytes());
        kepala.extend_from_slice(&posisi.to_le_bytes());
        posisi += p.len() as u32;
    }
    Ok(png.into_iter().fold(kepala, |mut a, p| {
        a.extend(p);
        a
    }))
}

#[cfg(test)]
mod uji {
    #[test]
    fn ico_sah() {
        let b = super::ico(super::IKON_SVG).unwrap();
        assert_eq!(&b[..6], &[0, 0, 1, 0, 9, 0]);
        // Entri terakhir menunjuk ke PNG 256 px di dalam file.
        let e = 6 + 16 * 8;
        let pos = u32::from_le_bytes(b[e + 12..e + 16].try_into().unwrap()) as usize;
        assert_eq!(&b[pos + 1..pos + 4], b"PNG");
    }

    #[test]
    fn logo_tergambar() {
        let pix = super::gambar(super::IKON_SVG, 64).unwrap();
        // Tengah ikon berwarna (tanda putih atau latar teal), pojok luar transparan.
        assert!(pix.pixel(32, 32).unwrap().alpha() > 200);
        assert_eq!(pix.pixel(0, 0).unwrap().alpha(), 0);
        assert!(super::ikon_jendela().is_some());
        assert!(super::gambar(super::TANDA_PUTIH_SVG, 64).is_ok());
    }
}
