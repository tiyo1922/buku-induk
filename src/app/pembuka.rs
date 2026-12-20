//! Animasi pembuka CLIRA (± 3 detik, bisa dilewati dengan klik atau tombol apa saja):
//! 1. latar bergradasi dari ungu–teal tua ke teal, dengan cahaya lembut yang membesar;
//! 2. ikon CLIRA membal masuk di tengah, lalu huruf C-L-I-R-A muncul satu per satu;
//! 3. latar memudar, ikon meluncur dan mengecil ke tempatnya di sidebar, nama ikut pindah
//!    menjadi judul sidebar.

use super::*;

/// Mulai meluncur ke sidebar (detik sejak aplikasi tampil).
const T_GERAK: f64 = 2.3;
/// Lama meluncur.
const LAMA_GERAK: f64 = 0.85;
const NAMA: &str = "CLIRA";
const UKURAN_NAMA: f32 = 46.0;
const UKURAN_IKON: f32 = 132.0;

#[derive(Default)]
pub(super) struct Pembuka {
    /// Waktu animasi berjalan (detik). Ditambah per frame dengan langkah yang dibatasi,
    /// sehingga frame yang lambat membuat animasi sedikit tertahan, bukan meloncat.
    t: f64,
    mulai: bool,
    /// Jumlah frame berturut-turut dengan ukuran jendela yang sama (menunggu jendela selesai membesar).
    stabil: u32,
    layar_lalu: Option<Rect>,
    pub(super) selesai: bool,
    /// Tempat logo di sidebar (diisi sidebar setiap kali digambar).
    pub(super) sasaran_logo: Option<Rect>,
    /// Catatan lama tiap frame (untuk BUKU_INDUK_PEMBUKA_LOG).
    catatan_dt: Vec<f32>,
}

fn jepit(x: f64) -> f32 {
    x.clamp(0.0, 1.0) as f32
}
fn keluar(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}
fn masuk_keluar(x: f32) -> f32 {
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}
/// Sedikit melampaui lalu kembali (efek membal).
fn membal(x: f32) -> f32 {
    let (c1, c3) = (1.70158, 2.70158);
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}
fn antara(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn antara_kotak(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

/// Ikon CLIRA: kotak teal bersudut bulat dengan tanda putih.
pub(super) fn cat_logo(ui: &egui::Ui, kotak: Rect, alfa: f32) {
    // Tetap digambar walau tak terlihat (alfa 0), supaya gambar logo sudah dimuat sebelum animasi mulai.
    let p = ui.painter();
    p.rect_filled(kotak, kotak.width() * 0.24, TEAL.gamma_multiply(alfa));
    let tinggi = kotak.height() * 0.6;
    let tanda = Rect::from_center_size(kotak.center(), Vec2::new(tinggi * RASIO_TANDA, tinggi));
    if let Some((tekstur, uv)) = tekstur_tanda_putih(ui.ctx()) {
        p.image(tekstur.id(), tanda, uv, Color32::WHITE.gamma_multiply(alfa));
    }
}

impl AppBukuInduk {
    pub(super) fn ui_pembuka(&mut self, ctx: &egui::Context) {
        if self.pembuka.selesai {
            return;
        }
        let layar = ctx.content_rect();
        ctx.request_repaint();
        // Tunggu jendela selesai membesar & beberapa frame pertama (memuat data, gambar) lewat dulu,
        // agar animasi dimulai mulus. Sementara itu latar awal sudah tampil.
        if !self.pembuka.mulai {
            self.pembuka.stabil = if self.pembuka.layar_lalu == Some(layar) { self.pembuka.stabil + 1 } else { 0 };
            self.pembuka.layar_lalu = Some(layar);
            if self.pembuka.stabil >= 6 {
                self.pembuka.mulai = true;
            }
        } else {
            // BUKU_INDUK_PEMBUKA_LAMBAT=5 memperlambat animasi 5× (untuk memeriksa setiap tahap).
            let lambat = std::env::var("BUKU_INDUK_PEMBUKA_LAMBAT").ok().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0).unwrap_or(1.0);
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 1.0 / 30.0) as f64;
            self.pembuka.t += dt / lambat;
        }
        // Klik atau tekan tombol: langsung ke tahap meluncur.
        let lewati = ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        if lewati && self.pembuka.t < T_GERAK {
            self.pembuka.mulai = true;
            self.pembuka.t = T_GERAK;
        }
        let t = self.pembuka.t;
        if self.pembuka.mulai && std::env::var("BUKU_INDUK_PEMBUKA_LOG").is_ok() {
            self.pembuka.catatan_dt.push(ctx.input(|i| i.unstable_dt));
        }
        if t >= T_GERAK + LAMA_GERAK {
            self.pembuka.selesai = true;
            let d = &self.pembuka.catatan_dt;
            if !d.is_empty() {
                let rata = d.iter().sum::<f32>() / d.len() as f32;
                let terlama = d.iter().cloned().fold(0.0, f32::max);
                let lambat = d.iter().filter(|x| **x > 1.0 / 55.0).count();
                eprintln!("pembuka: {} frame, rata-rata {:.1} fps, frame terlama {:.1} ms, {} frame di bawah 55 fps", d.len(), 1.0 / rata, terlama * 1000.0, lambat);
            }
            return;
        }

        let gerak = masuk_keluar(jepit((t - T_GERAK) / LAMA_GERAK));
        let alfa_latar = 1.0 - keluar(jepit((t - T_GERAK) / (LAMA_GERAK * 0.8)));
        let sasaran_logo = self.pembuka.sasaran_logo;

        egui::Area::new(egui::Id::unique("pembuka_clira"))
            .order(egui::Order::Foreground)
            .fixed_pos(layar.min)
            .interactable(true)
            .show(ctx, |ui| {
                // Menahan klik agar tidak tembus ke aplikasi di belakang.
                ui.allocate_rect(layar, Sense::click());
                let p = ui.painter();

                // ---- 1. Latar: gradasi bergeser dari ungu–teal tua ke teal tua–teal, plus cahaya lembut.
                if alfa_latar > 0.0 {
                    let g = keluar(jepit(t / 1.4));
                    let kiri_atas = UNGU.lerp_to_gamma(TEAL_TUA, g).gamma_multiply(alfa_latar);
                    let kanan_bawah = TEAL_TUA.lerp_to_gamma(TEAL, g).gamma_multiply(alfa_latar);
                    gradasi(p, layar, 0.0, kiri_atas, kanan_bawah);
                    let r = keluar(jepit(t / 1.6)) * layar.width().max(layar.height()) * 0.42;
                    // Cahaya lembut: banyak lingkaran tipis bertumpuk agar tidak tampak bertingkat.
                    for i in 0..24 {
                        let k = 1.0 - i as f32 / 24.0;
                        p.circle_filled(layar.center(), r * k, Color32::from_white_alpha((1.6 * alfa_latar).round().max(1.0) as u8));
                    }
                }

                // ---- 2. Ikon: membal masuk, lalu meluncur ke sidebar.
                let pusat = layar.center() - Vec2::new(0.0, 46.0);
                let masuk = jepit((t - 0.15) / 0.7);
                let skala = if masuk >= 1.0 { 1.0 } else { antara(0.55, 1.0, membal(masuk)) };
                let awal = Rect::from_center_size(pusat, Vec2::splat(UKURAN_IKON * skala));
                let (kotak_logo, alfa_logo) = match sasaran_logo {
                    Some(s) if gerak > 0.0 => (antara_kotak(awal, s, gerak), 1.0),
                    None if gerak > 0.0 => (awal, 1.0 - gerak),
                    _ => (awal, keluar(masuk)),
                };
                {
                    let bayang = egui::epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha((60.0 * alfa_logo * (1.0 - gerak)) as u8) };
                    p.add(bayang.as_shape(kotak_logo, kotak_logo.width() * 0.24));
                    cat_logo(ui, kotak_logo, alfa_logo);
                }

                // ---- 3. Nama: huruf muncul satu per satu, lalu memudar di tempat saat logo meluncur.
                // Ukuran huruf tetap, jadi huruf hanya dibentuk sekali (tidak membebani frame).
                let pudar = 1.0 - keluar(jepit(f64::from(gerak) * 2.2));
                let font = huruf(FONT_TEBAL, UKURAN_NAMA);
                let jarak_huruf = 10.0;
                let huruf_g: Vec<_> = NAMA.chars().map(|c| ui.painter().layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)).collect();
                let lebar: f32 = huruf_g.iter().map(|g| g.size().x).sum::<f32>() + jarak_huruf * (huruf_g.len() as f32 - 1.0);
                let tinggi = huruf_g.first().map(|g| g.size().y).unwrap_or(UKURAN_NAMA);
                let mulai_nama = Pos2::new(layar.center().x - lebar / 2.0, pusat.y + UKURAN_IKON / 2.0 + 26.0);
                let mut x = mulai_nama.x;
                for (i, g) in huruf_g.into_iter().enumerate() {
                    let muncul = keluar(jepit((t - 0.75 - i as f64 * 0.08) / 0.45));
                    let geser = (1.0 - muncul) * 16.0;
                    let lebar_g = g.size().x;
                    let alfa = muncul * pudar;
                    if alfa > 0.0 {
                        ui.painter().galley_with_override_text_color(Pos2::new(x, mulai_nama.y + geser), g, Color32::WHITE.gamma_multiply(alfa));
                    }
                    x += lebar_g + jarak_huruf;
                }

                // Keterangan di bawah nama: muncul, lalu memudar saat meluncur.
                let alfa_ket = keluar(jepit((t - 1.35) / 0.5)) * (1.0 - jepit(f64::from(gerak) * 2.5));
                if alfa_ket > 0.0 {
                    ui.painter().text(
                        Pos2::new(layar.center().x, mulai_nama.y + tinggi + 14.0),
                        Align2::CENTER_TOP,
                        "Buku Induk Anak Didik TK",
                        huruf(FONT_SEDANG, 16.0),
                        Color32::from_white_alpha((215.0 * alfa_ket) as u8),
                    );
                }
            });
    }
}
