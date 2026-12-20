//! Sistem tampilan: warna, huruf (Plus Jakarta Sans), ikon Solar (garis), dan
//! komponen dasar (tombol, kartu, lencana, tab, peringatan, dst.).

use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Layout, Margin,
    Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Vec2,
};

// ---------------------------------------------------------------------------
// Warna
// ---------------------------------------------------------------------------

// Palet: lilac #CCABD8 · ungu #8474A1 · teal muda #6EC6CA · teal #08979D · teal tua #055B5C.
// Teal menjadi warna utama (tombol, menu aktif); ungu sebagai aksen. Warna netral diberi
// sedikit nuansa teal agar menyatu, tetapi tetap tenang dan profesional.

#[allow(dead_code)]
pub const LILAC: Color32 = Color32::from_rgb(0xCC, 0xAB, 0xD8);
pub const UNGU: Color32 = Color32::from_rgb(0x84, 0x74, 0xA1);
pub const UNGU_MUDA: Color32 = Color32::from_rgb(0xF3, 0xEF, 0xF8);
pub const UNGU_GARIS: Color32 = Color32::from_rgb(0xDD, 0xD0, 0xE8);
#[allow(dead_code)]
pub const TEAL_MUDA: Color32 = Color32::from_rgb(0x6E, 0xC6, 0xCA);
pub const TEAL: Color32 = Color32::from_rgb(0x08, 0x97, 0x9D);
pub const TEAL_TUA: Color32 = Color32::from_rgb(0x05, 0x5B, 0x5C);

pub const LATAR: Color32 = Color32::from_rgb(244, 246, 247);
pub const LATAR_KERTAS: Color32 = Color32::from_rgb(228, 233, 235);
pub const KARTU: Color32 = Color32::WHITE;
pub const PERMUKAAN: Color32 = Color32::from_rgb(248, 250, 250);
pub const GARIS: Color32 = Color32::from_rgb(226, 231, 233);
pub const GARIS_LEMBUT: Color32 = Color32::from_rgb(239, 242, 243);
pub const GARIS_TEGAS: Color32 = Color32::from_rgb(204, 213, 216);

pub const TEKS: Color32 = Color32::from_rgb(22, 38, 43);
pub const TEKS_SEDANG: Color32 = Color32::from_rgb(54, 71, 77);
pub const TEKS_LEMBUT: Color32 = Color32::from_rgb(102, 119, 124);
pub const TEKS_PUDAR: Color32 = Color32::from_rgb(154, 168, 172);

pub const PRIMER: Color32 = TEAL;
#[allow(dead_code)]
pub const PRIMER_TUA: Color32 = TEAL_TUA;
pub const PRIMER_MUDA: Color32 = Color32::from_rgb(231, 246, 246);
pub const PRIMER_GARIS: Color32 = Color32::from_rgb(180, 226, 228);

pub const SUKSES: Color32 = Color32::from_rgb(5, 150, 105);
pub const SUKSES_MUDA: Color32 = Color32::from_rgb(236, 253, 245);
pub const SUKSES_GARIS: Color32 = Color32::from_rgb(167, 243, 208);
pub const PERINGATAN: Color32 = Color32::from_rgb(217, 119, 6);
pub const PERINGATAN_MUDA: Color32 = Color32::from_rgb(255, 251, 235);
pub const PERINGATAN_GARIS: Color32 = Color32::from_rgb(253, 230, 138);
pub const BAHAYA: Color32 = Color32::from_rgb(220, 38, 38);
pub const BAHAYA_MUDA: Color32 = Color32::from_rgb(254, 242, 242);
pub const BAHAYA_GARIS: Color32 = Color32::from_rgb(254, 202, 202);
pub const INFO: Color32 = UNGU;
pub const INFO_MUDA: Color32 = UNGU_MUDA;
pub const INFO_GARIS: Color32 = UNGU_GARIS;

/// Warna kelompok: (warna utama, warna latar lembut).
pub fn warna_kelompok(k: &str) -> (Color32, Color32) {
    match k.to_uppercase().as_str() {
        "A" => (UNGU, UNGU_MUDA),
        "B" => (TEAL, PRIMER_MUDA),
        "C" => (TEAL_TUA, Color32::from_rgb(227, 239, 239)),
        "D" => (Color32::from_rgb(176, 104, 160), Color32::from_rgb(250, 240, 248)),
        "" => (TEKS_LEMBUT, GARIS_LEMBUT),
        _ => (Color32::from_rgb(95, 82, 130), Color32::from_rgb(240, 237, 246)),
    }
}

/// Persegi bersudut bulat dengan gradasi diagonal (kiri atas `a` → kanan bawah `b`).
pub fn gradasi(painter: &egui::Painter, rect: Rect, radius: f32, a: Color32, b: Color32) {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut titik: Vec<Pos2> = Vec::new();
    let sudut = [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ];
    for (pusat, mulai) in sudut {
        for i in 0..=8 {
            let t = (mulai + 90.0 * i as f32 / 8.0).to_radians();
            titik.push(pusat + Vec2::new(t.cos(), t.sin()) * r);
        }
    }
    let warna = |p: Pos2| {
        let t = (((p.x - rect.left()) / rect.width().max(1.0)) + ((p.y - rect.top()) / rect.height().max(1.0))) / 2.0;
        a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), warna(rect.center()));
    for p in &titik {
        mesh.colored_vertex(*p, warna(*p));
    }
    let n = titik.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Nada {
    Info,
    Sukses,
    Peringatan,
    Bahaya,
}

impl Nada {
    /// (warna utama, latar, garis, ikon)
    pub fn warna(self) -> (Color32, Color32, Color32, &'static str) {
        match self {
            Nada::Info => (INFO, INFO_MUDA, INFO_GARIS, "info-circle"),
            Nada::Sukses => (SUKSES, SUKSES_MUDA, SUKSES_GARIS, "check-circle"),
            Nada::Peringatan => (PERINGATAN, PERINGATAN_MUDA, PERINGATAN_GARIS, "danger-triangle"),
            Nada::Bahaya => (BAHAYA, BAHAYA_MUDA, BAHAYA_GARIS, "danger-circle"),
        }
    }
}

// ---------------------------------------------------------------------------
// Huruf
// ---------------------------------------------------------------------------

pub const FONT_SEDANG: &str = "sedang";
pub const FONT_SEMI: &str = "semi";
pub const FONT_TEBAL: &str = "tebal";

pub fn pasang_font(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let tambah = |f: &mut FontDefinitions, nama: &str, data: &'static [u8]| {
        f.font_data.insert(nama.to_string(), Arc::new(FontData::from_static(data)));
    };
    tambah(&mut f, "Jakarta", include_bytes!("../assets/font/PlusJakartaSans-Regular.ttf"));
    tambah(&mut f, "JakartaMedium", include_bytes!("../assets/font/PlusJakartaSans-Medium.ttf"));
    tambah(&mut f, "JakartaSemi", include_bytes!("../assets/font/PlusJakartaSans-SemiBold.ttf"));
    tambah(&mut f, "JakartaBold", include_bytes!("../assets/font/PlusJakartaSans-Bold.ttf"));

    // Font bawaan egui tetap dipakai sebagai cadangan (simbol).
    let cadangan = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "Jakarta".into());
    for (keluarga, nama) in [(FONT_SEDANG, "JakartaMedium"), (FONT_SEMI, "JakartaSemi"), (FONT_TEBAL, "JakartaBold")] {
        let mut daftar = vec![nama.to_string()];
        daftar.extend(cadangan.iter().cloned());
        f.families.insert(FontFamily::Name(keluarga.into()), daftar);
    }

    // Font kertas untuk pratinjau cetak: Tinos (ukuran huruf sama dengan Times New Roman).
    for (keluarga, nama, data) in crate::pratinjau::DATA_TINOS {
        tambah(&mut f, nama, data);
        let mut daftar = vec![nama.to_string()];
        daftar.extend(cadangan.iter().cloned());
        f.families.insert(FontFamily::Name(keluarga.into()), daftar);
    }
    ctx.set_fonts(f);
}

pub fn huruf(keluarga: &str, ukuran: f32) -> FontId {
    FontId::new(ukuran, FontFamily::Name(keluarga.into()))
}

pub fn teks(t: impl Into<String>, ukuran: f32) -> RichText {
    RichText::new(t).size(ukuran).color(TEKS_SEDANG)
}

pub fn sedang(t: impl Into<String>, ukuran: f32) -> RichText {
    RichText::new(t).family(FontFamily::Name(FONT_SEDANG.into())).size(ukuran).color(TEKS)
}

pub fn semi(t: impl Into<String>, ukuran: f32) -> RichText {
    RichText::new(t).family(FontFamily::Name(FONT_SEMI.into())).size(ukuran).color(TEKS)
}

pub fn tebal(t: impl Into<String>, ukuran: f32) -> RichText {
    RichText::new(t).family(FontFamily::Name(FONT_TEBAL.into())).size(ukuran).color(TEKS)
}

pub fn lembut(t: impl Into<String>) -> RichText {
    RichText::new(t).color(TEKS_LEMBUT).size(13.0)
}

/// Label bagian kecil berhuruf kapital (mis. "MENU UTAMA").
pub fn label_bagian(t: &str) -> RichText {
    semi(t.to_uppercase(), 11.0).color(TEKS_PUDAR).extra_letter_spacing(0.8)
}

pub fn atur_gaya(ctx: &egui::Context) {
    pasang_font(ctx);
    egui_extras::install_image_loaders(ctx);
    ctx.set_theme(egui::Theme::Light);
    ctx.global_style_mut(|s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Name(FONT_SEDANG.into())));
        s.text_styles.insert(TextStyle::Heading, FontId::new(20.0, FontFamily::Name(FONT_TEBAL.into())));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.scroll.bar_width = 7.0;
        s.interaction.selectable_labels = false;

        let v = &mut s.visuals;
        v.override_text_color = Some(TEKS_SEDANG);
        v.panel_fill = LATAR;
        v.window_fill = KARTU;
        v.window_stroke = Stroke::new(1.0, GARIS);
        v.window_corner_radius = CornerRadius::same(12);
        v.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(30) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(22) };
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = PERMUKAAN;
        v.selection.bg_fill = PRIMER_GARIS;
        v.selection.stroke = Stroke::new(1.5, PRIMER);
        v.hyperlink_color = PRIMER;
        v.text_cursor.stroke = Stroke::new(1.5, PRIMER);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(8);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, GARIS);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEKS_SEDANG);
        v.widgets.inactive.bg_fill = KARTU;
        v.widgets.inactive.weak_bg_fill = KARTU;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, GARIS_TEGAS);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEKS_SEDANG);
        v.widgets.hovered.bg_fill = PERMUKAAN;
        v.widgets.hovered.weak_bg_fill = PERMUKAAN;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, TEKS_PUDAR);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEKS);
        v.widgets.active.bg_fill = GARIS_LEMBUT;
        v.widgets.active.weak_bg_fill = GARIS_LEMBUT;
        v.widgets.active.bg_stroke = Stroke::new(1.0, PRIMER);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEKS);
        v.widgets.open.weak_bg_fill = PERMUKAAN;
        v.widgets.open.bg_stroke = Stroke::new(1.0, PRIMER);
    });
}

// ---------------------------------------------------------------------------
// Ikon Solar (garis & tebal, lisensi MIT) — warnanya diganti saat dipakai.
// ---------------------------------------------------------------------------

macro_rules! daftar_ikon {
    ($($nama:literal),* $(,)?) => {
        fn svg_ikon(nama: &str) -> &'static [u8] {
            match nama {
                $($nama => include_bytes!(concat!("../assets/ikon/", $nama, ".svg")),)*
                _ => include_bytes!("../assets/ikon/question-circle.svg"),
            }
        }
    };
}

daftar_ikon!(
    "widget-5", "users-group-two-rounded", "eye", "printer-minimalistic", "settings-minimalistic",
    "question-circle", "book-bookmark", "file-text", "folder-open", "folder-with-files", "upload-minimalistic",
    "download-minimalistic", "magnifer", "check-circle", "close-circle", "danger-triangle", "danger-circle",
    "info-circle", "alt-arrow-left", "alt-arrow-right", "alt-arrow-down", "add-circle", "trash-bin-minimalistic",
    "restart", "pen-2", "copy", "calendar-mark", "user-rounded", "user-id", "document-text", "document-add",
    "clipboard-check", "clipboard-list", "chart-2", "lightbulb-minimalistic", "shield-check", "smile-circle",
    "heart-pulse", "medical-kit", "star", "smartphone", "users-group-rounded", "buildings", "buildings-2",
    "square-academic-cap", "magnifer-zoom-in", "magnifer-zoom-out", "lock-keyhole-minimalistic",
    "checklist-minimalistic", "file-check", "cloud-upload", "layers-minimalistic", "history", "map-point",
    "tuning-2", "documents-minimalistic", "stars",
);

fn svg_ikon_tebal(nama: &str) -> Option<&'static [u8]> {
    Some(match nama {
        "widget-5" => include_bytes!("../assets/ikon/aktif/widget-5.svg"),
        "users-group-two-rounded" => include_bytes!("../assets/ikon/aktif/users-group-two-rounded.svg"),
        "eye" => include_bytes!("../assets/ikon/aktif/eye.svg"),
        "printer-minimalistic" => include_bytes!("../assets/ikon/aktif/printer-minimalistic.svg"),
        "settings-minimalistic" => include_bytes!("../assets/ikon/aktif/settings-minimalistic.svg"),
        "question-circle" => include_bytes!("../assets/ikon/aktif/question-circle.svg"),
        "book-bookmark" => include_bytes!("../assets/ikon/aktif/book-bookmark.svg"),
        "check-circle" => include_bytes!("../assets/ikon/aktif/check-circle.svg"),
        _ => return None,
    })
}

fn hex(c: Color32) -> String {
    format!("{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn buat_gambar(kunci: String, svg: &[u8], warna: Color32, ukuran: f32) -> egui::Image<'static> {
    let svg = String::from_utf8_lossy(svg).replace("#1C274C", &format!("#{}", hex(warna)));
    egui::Image::from_bytes(kunci, svg.into_bytes()).fit_to_exact_size(Vec2::splat(ukuran))
}

/// Tanda CLIRA putih sebagai tekstur, digambar dari SVG sekali saja (512 px) lalu dipakai ulang.
/// Sengaja tidak memakai `Image::paint_at`: fungsi itu menggambar ulang SVG setiap kali ukurannya
/// berubah, sehingga animasi yang mengubah ukuran logo menjadi sangat berat.
/// Mengembalikan tekstur dan bagian (uv) yang berisi tanda.
pub fn tekstur_tanda_putih(ctx: &egui::Context) -> Option<(egui::TextureHandle, Rect)> {
    const N: u32 = 512;
    let id = egui::Id::unique("tekstur_tanda_clira");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some((t, Rect::from_min_max(Pos2::ZERO, Pos2::new(RASIO_TANDA, 1.0))));
    }
    let pix = crate::logo::gambar(crate::logo::TANDA_PUTIH_SVG, N).ok()?;
    let gambar = egui::ColorImage::from_rgba_premultiplied([N as usize, N as usize], pix.data());
    let t = ctx.load_texture("tanda_clira", gambar, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some((t, Rect::from_min_max(Pos2::ZERO, Pos2::new(RASIO_TANDA, 1.0))))
}

/// Lebar : tinggi tanda CLIRA (viewBox 351.85 × 460.82).
pub const RASIO_TANDA: f32 = 351.85 / 460.82;

/// Ikon garis berwarna.
pub fn gambar_ikon(nama: &str, warna: Color32, ukuran: f32) -> egui::Image<'static> {
    buat_gambar(format!("bytes://ikon/{nama}-{}.svg", hex(warna)), svg_ikon(nama), warna, ukuran)
}

/// Ikon versi tebal (untuk menu yang sedang aktif); jatuh ke versi garis bila tidak ada.
pub fn gambar_ikon_tebal(nama: &str, warna: Color32, ukuran: f32) -> egui::Image<'static> {
    match svg_ikon_tebal(nama) {
        Some(svg) => buat_gambar(format!("bytes://ikon-tebal/{nama}-{}.svg", hex(warna)), svg, warna, ukuran),
        None => gambar_ikon(nama, warna, ukuran),
    }
}

pub fn ikon(ui: &mut egui::Ui, nama: &str, warna: Color32, ukuran: f32) -> Response {
    ui.add(gambar_ikon(nama, warna, ukuran))
}

/// Ikon di dalam kotak bersudut lembut.
pub fn ikon_kotak(ui: &mut egui::Ui, nama: &str, warna: Color32, latar: Color32, ukuran: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ukuran), Sense::hover());
    ui.painter().rect_filled(rect, ukuran * 0.25, latar);
    let isi = ukuran * 0.52;
    ui.put(Rect::from_center_size(rect.center(), Vec2::splat(isi)), gambar_ikon(nama, warna, isi));
    resp
}

/// Ikon di dalam lingkaran lembut.
pub fn ikon_bulat(ui: &mut egui::Ui, nama: &str, warna: Color32, latar: Color32, ukuran: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ukuran), Sense::hover());
    ui.painter().circle_filled(rect.center(), ukuran / 2.0, latar);
    let isi = ukuran * 0.5;
    ui.put(Rect::from_center_size(rect.center(), Vec2::splat(isi)), gambar_ikon(nama, warna, isi));
    resp
}

// ---------------------------------------------------------------------------
// Kartu & tata letak
// ---------------------------------------------------------------------------

fn bayangan_kartu() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(8) }
}

/// Kartu putih standar.
pub fn kartu<R>(ui: &mut egui::Ui, isi: impl FnOnce(&mut egui::Ui) -> R) -> R {
    kartu_margin(ui, 20, isi)
}

pub fn kartu_margin<R>(ui: &mut egui::Ui, margin: i8, isi: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::default()
        .fill(KARTU)
        .stroke(Stroke::new(1.0, GARIS))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(margin))
        .shadow(bayangan_kartu())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            isi(ui)
        })
        .inner
}

/// Kepala kartu: judul + keterangan, dengan tempat aksi di kanan.
pub fn kepala_kartu(ui: &mut egui::Ui, judul: &str, ket: &str, kanan: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(semi(judul, 15.0));
            if !ket.is_empty() {
                ui.label(lembut(ket));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), kanan);
    });
}

/// Garis pemisah tipis selebar tempat.
pub fn pemisah(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, GARIS_LEMBUT);
}

/// Isi dengan lebar maksimum, rata tengah.
pub fn tengah_maks<R>(ui: &mut egui::Ui, maks: f32, isi: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let lebar = ui.available_width().min(maks);
    let sisi = ((ui.available_width() - lebar) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(sisi);
        ui.allocate_ui_with_layout(Vec2::new(lebar, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(lebar);
            isi(ui)
        })
        .inner
    })
    .inner
}

// ---------------------------------------------------------------------------
// Tombol
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum JenisTombol {
    Utama,
    Sekunder,
    Hantu,
    Bahaya,
    Sukses,
}

pub fn tombol_ukuran(ui: &mut egui::Ui, jenis: JenisTombol, ikon_nama: Option<&str>, teks_t: &str, tinggi: f32) -> Response {
    let (isi, latar, garis) = match jenis {
        JenisTombol::Utama => (Color32::WHITE, PRIMER, PRIMER),
        JenisTombol::Sukses => (Color32::WHITE, SUKSES, SUKSES),
        JenisTombol::Bahaya => (BAHAYA, KARTU, BAHAYA_GARIS),
        JenisTombol::Sekunder => (TEKS_SEDANG, KARTU, GARIS_TEGAS),
        JenisTombol::Hantu => (PRIMER, Color32::TRANSPARENT, Color32::TRANSPARENT),
    };
    let aktif = ui.is_enabled();
    let besar = tinggi >= 42.0;
    let label = sedang(teks_t, if besar { 14.5 } else { 13.5 }).color(isi);
    let b = match ikon_nama {
        Some(n) => egui::Button::image_and_text(gambar_ikon(n, isi, if besar { 19.0 } else { 17.0 }), label),
        None => egui::Button::new(label),
    };
    let r = ui.add(
        b.fill(latar)
            .stroke(Stroke::new(1.0, garis))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, tinggi)),
    );
    r.on_hover_cursor(if aktif { egui::CursorIcon::PointingHand } else { egui::CursorIcon::NotAllowed })
}

pub fn tombol(ui: &mut egui::Ui, jenis: JenisTombol, ikon_nama: &str, teks_t: &str) -> Response {
    tombol_ukuran(ui, jenis, if ikon_nama.is_empty() { None } else { Some(ikon_nama) }, teks_t, 36.0)
}

/// Tombol kotak berisi ikon saja (mis. panah sebelumnya/berikutnya).
pub fn tombol_ikon(ui: &mut egui::Ui, ikon_nama: &str, petunjuk: &str) -> Response {
    let warna = if ui.is_enabled() { TEKS_SEDANG } else { TEKS_PUDAR };
    ui.add(
        egui::Button::image(gambar_ikon(ikon_nama, warna, 18.0))
            .fill(KARTU)
            .stroke(Stroke::new(1.0, GARIS_TEGAS))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::splat(34.0)),
    )
    .on_hover_text(petunjuk)
}

/// Tombol tutup (×) berwarna merah, untuk jendela di dalam aplikasi.
pub fn tombol_tutup(ui: &mut egui::Ui, petunjuk: &str) -> Response {
    ui.add(
        egui::Button::image(gambar_ikon("close-circle", BAHAYA, 18.0))
            .fill(BAHAYA_MUDA)
            .stroke(Stroke::new(1.0, BAHAYA_GARIS))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::splat(34.0)),
    )
    .on_hover_text(petunjuk)
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Tautan teks berwarna primer (dengan ikon opsional).
pub fn tautan(ui: &mut egui::Ui, ikon_nama: &str, teks_t: &str) -> Response {
    let label = sedang(teks_t, 13.0).color(PRIMER);
    let b = if ikon_nama.is_empty() {
        egui::Button::new(label)
    } else {
        egui::Button::image_and_text(gambar_ikon(ikon_nama, PRIMER, 15.0), label)
    };
    ui.add(b.frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------------------
// Lencana, segmen, tab
// ---------------------------------------------------------------------------

/// Lencana kecil berwarna.
pub fn lencana(ui: &mut egui::Ui, teks_l: &str, warna: Color32, latar: Color32) -> Response {
    egui::Frame::default()
        .fill(latar)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| ui.label(semi(teks_l, 12.0).color(warna)))
        .response
}

/// Lencana digambar langsung (untuk baris tabel). Mengembalikan lebarnya.
pub fn lencana_cat(painter: &egui::Painter, kiri_tengah: Pos2, teks_l: &str, warna: Color32, latar: Color32) -> f32 {
    let g = painter.layout_no_wrap(teks_l.to_string(), huruf(FONT_SEMI, 12.0), warna);
    let r = Rect::from_min_size(Pos2::new(kiri_tengah.x, kiri_tengah.y - 11.0), Vec2::new(g.size().x + 16.0, 22.0));
    painter.rect_filled(r, 6.0, latar);
    painter.galley(Pos2::new(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, warna);
    r.width()
}

/// Kontrol segmen (pilihan berdampingan). Mengembalikan true bila nilai berubah.
pub fn segmen<T: PartialEq + Clone>(ui: &mut egui::Ui, nilai: &mut T, pilihan: &[(T, String)]) -> bool {
    let mut berubah = false;
    egui::Frame::default()
        .fill(GARIS_LEMBUT)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (v, label) in pilihan {
                    let dipilih = *nilai == *v;
                    let b = egui::Button::new(sedang(label, 13.0).color(if dipilih { TEKS } else { TEKS_LEMBUT }))
                        .fill(if dipilih { KARTU } else { Color32::TRANSPARENT })
                        .stroke(if dipilih { Stroke::new(1.0, GARIS) } else { Stroke::NONE })
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(0.0, 28.0));
                    if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !dipilih {
                        *nilai = v.clone();
                        berubah = true;
                    }
                }
            });
        });
    berubah
}

/// Deretan tab bergaris bawah. Mengembalikan true bila tab berubah.
pub fn tab_garis<T: PartialEq + Clone>(ui: &mut egui::Ui, nilai: &mut T, pilihan: &[(T, &str, &str)]) -> bool {
    let mut berubah = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        for (v, ik, label) in pilihan {
            let dipilih = *nilai == *v;
            let warna = if dipilih { PRIMER } else { TEKS_LEMBUT };
            let r = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if !ik.is_empty() {
                        ikon(ui, ik, warna, 17.0);
                    }
                    ui.label(sedang(*label, 14.0).color(warna));
                })
                .response;
            let rect = Rect::from_min_max(r.rect.min - Vec2::new(4.0, 6.0), Pos2::new(r.rect.right() + 4.0, r.rect.bottom() + 11.0));
            let klik = ui.interact(rect, ui.scope_id().with(("tab", *label)), Sense::click());
            let bawah = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 2.0), rect.max);
            if dipilih {
                ui.painter().rect_filled(bawah, 1.0, PRIMER);
            } else if klik.hovered() {
                ui.painter().rect_filled(bawah, 1.0, GARIS_TEGAS);
            }
            if klik.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !dipilih {
                *nilai = v.clone();
                berubah = true;
            }
        }
    });
    ui.add_space(10.0);
    let (garis, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(garis, 0.0, GARIS);
    ui.add_space(6.0);
    berubah
}

/// Pilihan cepat berbentuk pil kecil.
pub fn pil(ui: &mut egui::Ui, dipilih: bool, teks_p: &str) -> Response {
    ui.add(
        egui::Button::new(sedang(teks_p, 12.5).color(if dipilih { PRIMER } else { TEKS_SEDANG }))
            .fill(if dipilih { PRIMER_MUDA } else { KARTU })
            .stroke(Stroke::new(1.0, if dipilih { PRIMER_GARIS } else { GARIS }))
            .corner_radius(CornerRadius::same(14))
            .min_size(Vec2::new(0.0, 26.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kotak centang yang digambar (dipakai di tabel).
pub fn cat_centang(painter: &egui::Painter, kotak: Rect, dicentang: bool, sebagian: bool) {
    if dicentang || sebagian {
        painter.rect_filled(kotak, 4.0, PRIMER);
        if dicentang {
            let a = Pos2::new(kotak.left() + kotak.width() * 0.24, kotak.center().y + 0.5);
            let b = Pos2::new(kotak.left() + kotak.width() * 0.43, kotak.bottom() - kotak.height() * 0.28);
            let c = Pos2::new(kotak.right() - kotak.width() * 0.22, kotak.top() + kotak.height() * 0.3);
            painter.line_segment([a, b], Stroke::new(2.0, Color32::WHITE));
            painter.line_segment([b, c], Stroke::new(2.0, Color32::WHITE));
        } else {
            let y = kotak.center().y;
            painter.line_segment([Pos2::new(kotak.left() + 4.0, y), Pos2::new(kotak.right() - 4.0, y)], Stroke::new(2.0, Color32::WHITE));
        }
    } else {
        painter.rect(kotak, 4.0, KARTU, Stroke::new(1.5, GARIS_TEGAS), StrokeKind::Inside);
    }
}

pub fn inisial(nama: &str) -> String {
    nama.split_whitespace().take(2).filter_map(|k| k.chars().next()).collect::<String>().to_uppercase()
}

pub fn cat_avatar(painter: &egui::Painter, pusat: Pos2, ukuran: f32, nama: &str, warna: Color32, latar: Color32) {
    painter.circle_filled(pusat, ukuran / 2.0, latar);
    painter.text(pusat, Align2::CENTER_CENTER, inisial(nama), huruf(FONT_SEMI, ukuran * 0.36), warna);
}

/// Bulatan inisial nama (avatar).
#[allow(dead_code)]
pub fn avatar(ui: &mut egui::Ui, nama: &str, warna: Color32, latar: Color32, ukuran: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ukuran), Sense::hover());
    cat_avatar(ui.painter(), rect.center(), ukuran, nama, warna, latar);
    resp
}

/// Batang kemajuan kecil.
pub fn cat_kemajuan(painter: &egui::Painter, rect: Rect, nilai: f32, warna: Color32) {
    painter.rect_filled(rect, rect.height() / 2.0, GARIS_LEMBUT);
    let isi = Rect::from_min_size(rect.min, Vec2::new(rect.width() * nilai.clamp(0.0, 1.0), rect.height()));
    if isi.width() > 0.5 {
        painter.rect_filled(isi, rect.height() / 2.0, warna);
    }
}

// ---------------------------------------------------------------------------
// Peringatan & isian
// ---------------------------------------------------------------------------

/// Kotak pesan (info / sukses / peringatan / bahaya).
pub fn pesan(ui: &mut egui::Ui, nada: Nada, teks_p: impl Into<String>) {
    pesan_judul(ui, nada, "", teks_p);
}

pub fn pesan_judul(ui: &mut egui::Ui, nada: Nada, judul: &str, teks_p: impl Into<String>) {
    let (warna, latar, garis, ik) = nada.warna();
    egui::Frame::default()
        .fill(latar)
        .stroke(Stroke::new(1.0, garis))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ikon(ui, ik, warna, 18.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if !judul.is_empty() {
                        ui.label(semi(judul, 13.5));
                    }
                    ui.add(egui::Label::new(RichText::new(teks_p.into()).color(TEKS_SEDANG).size(13.0)).wrap());
                });
            });
        });
}

/// Label isian formulir (dengan keterangan opsional).
pub fn label_isian(ui: &mut egui::Ui, label: &str, ket: &str) {
    ui.add_space(2.0);
    ui.label(sedang(label, 13.0).color(TEKS_SEDANG));
    if !ket.is_empty() {
        ui.add_space(-5.0);
        ui.label(lembut(ket).size(12.0));
    }
}

/// Garis putus-putus mengelilingi kotak.
pub fn kotak_putus(painter: &egui::Painter, rect: Rect, warna: Color32) {
    let r = rect.shrink(1.0);
    let titik = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&titik, Stroke::new(1.5, warna), 8.0, 6.0));
}

/// Kartu angka ringkas (statistik).
pub fn kartu_angka(ui: &mut egui::Ui, ikon_nama: &str, warna: Color32, latar: Color32, label: &str, nilai: &str, ket: &str) {
    kartu_margin(ui, 18, |ui| {
        ui.horizontal(|ui| {
            ui.label(sedang(label, 13.0).color(TEKS_LEMBUT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ikon_kotak(ui, ikon_nama, warna, latar, 34.0);
            });
        });
        ui.add(egui::Label::new(tebal(nilai, 24.0)).truncate());
        ui.add(egui::Label::new(lembut(ket).size(12.5)).truncate());
    });
}

/// Baris "label   nilai" di dalam kartu.
pub fn baris_info(ui: &mut egui::Ui, label: &str, nilai: &str, lebar_label: f32) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(lebar_label, 20.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(lebar_label);
            ui.label(teks(label, 13.0).color(TEKS_LEMBUT));
        });
        let n = if nilai.trim().is_empty() { "-" } else { nilai };
        ui.add(egui::Label::new(sedang(n, 13.0)).truncate()).on_hover_text(nilai);
    });
}
