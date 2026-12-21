//! Jendela Cetak, disusun mirip jendela cetak macOS/Word agar terasa akrab:
//! printer & kertas di atas, lalu "Salinan & Halaman" dengan pratinjau kecil,
//! lalu bagian yang bisa dibuka-tutup (Yang dicetak, Tata letak, Info printer),
//! dan tombol PDF · Batal · Cetak di bawah.

use std::collections::BTreeSet;

use super::*;
use crate::printer::{self, OpsiCetak, Printer, Sisi, StatusPrinter};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum ModeHalaman {
    #[default]
    Semua,
    IniSaja,
    AnakIni,
    DariSampai,
    Rentang,
}

/// Lembar yang sudah disusun untuk dicetak; disusun ulang bila pilihan anak atau kertas berubah.
pub(super) struct SiapCetak {
    kunci: String,
    dokumen: Result<Vec<Dokumen>, String>,
    /// Setiap halaman: (urutan anak, halaman ke- pada lembar anak itu).
    halaman: Vec<(usize, usize)>,
    nama: Vec<String>,
}

pub(super) struct KeadaanCetak {
    printer_daftar: Vec<Printer>,
    /// Daftar printer yang sedang dibaca di latar (di Windows bisa ± 1 detik).
    printer_muat: Option<std::sync::mpsc::Receiver<Vec<Printer>>>,
    printer_pilih: String,
    salinan: u32,
    susun: bool,
    sisi: Sisi,
    mode: ModeHalaman,
    dari: u32,
    sampai: u32,
    rentang: String,
    /// Halaman yang sedang tampil di pratinjau (mulai 0).
    lihat: usize,
    tampil_pratinjau: bool,
    buka_salinan: bool,
    buka_cakupan: bool,
    buka_tata: bool,
    buka_info: bool,
    pesan: Option<String>,
    bantuan: bool,
    gulir_atas: bool,
    siap: Option<SiapCetak>,
}

impl Default for KeadaanCetak {
    fn default() -> Self {
        Self {
            printer_daftar: Vec::new(),
            printer_muat: None,
            printer_pilih: String::new(),
            salinan: 1,
            susun: true,
            sisi: Sisi::Satu,
            mode: ModeHalaman::Semua,
            dari: 1,
            sampai: 1,
            rentang: String::new(),
            lihat: 0,
            tampil_pratinjau: true,
            buka_salinan: true,
            buka_cakupan: false,
            buka_tata: false,
            buka_info: false,
            pesan: None,
            bantuan: false,
            gulir_atas: false,
            siap: None,
        }
    }
}

/// Baca rentang halaman seperti "2, 5-8" (nomor mulai 1) menjadi indeks halaman (mulai 0).
pub(super) fn baca_rentang(t: &str, total: usize) -> Result<BTreeSet<usize>, String> {
    let mut hasil = BTreeSet::new();
    for bagian in t.replace(['–', '—'], "-").split([',', ';']) {
        let b = bagian.trim();
        if b.is_empty() {
            continue;
        }
        let (a, z) = match b.split_once('-') {
            Some((a, z)) => (a.trim(), z.trim()),
            None => (b, b),
        };
        let angka = |x: &str| x.parse::<usize>().map_err(|_| format!("\"{b}\" bukan nomor halaman."));
        let a = angka(a)?;
        let z = if z.is_empty() { total } else { angka(z)? };
        if a == 0 || a > z {
            return Err(format!("Rentang \"{b}\" tidak benar."));
        }
        if z > total {
            return Err(format!("Halaman {z} tidak ada. Jumlahnya hanya {total} halaman."));
        }
        hasil.extend(a - 1..z);
    }
    if hasil.is_empty() {
        return Err("Tulis nomor halaman, misalnya 2, 5-8.".into());
    }
    Ok(hasil)
}

impl SiapCetak {
    fn pilihan(&self, c: &KeadaanCetak) -> Result<BTreeSet<usize>, String> {
        if let Err(e) = &self.dokumen {
            return Err(e.clone());
        }
        let total = self.halaman.len();
        match c.mode {
            ModeHalaman::Semua => Ok((0..total).collect()),
            ModeHalaman::IniSaja => Ok([c.lihat.min(total.saturating_sub(1))].into()),
            ModeHalaman::AnakIni => {
                let anak = self.halaman.get(c.lihat).map(|x| x.0);
                Ok((0..total).filter(|i| Some(self.halaman[*i].0) == anak).collect())
            }
            ModeHalaman::DariSampai => {
                if c.dari > c.sampai {
                    Err("Nomor \"dari\" lebih besar dari \"sampai\".".into())
                } else {
                    Ok((c.dari as usize - 1..(c.sampai as usize).min(total)).collect())
                }
            }
            ModeHalaman::Rentang => baca_rentang(&c.rentang, total),
        }
    }
}

impl AppBukuInduk {
    pub(super) fn buka_dialog_cetak(&mut self) {
        let c = &mut self.cetak_dlg;
        if printer::bisa_deteksi() {
            // Dibaca di latar supaya dialog langsung terbuka; daftar lama tetap tampil sementara.
            let (kirim, terima) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = kirim.send(printer::daftar());
            });
            c.printer_muat = Some(terima);
        }
        c.pesan = None;
        c.mode = ModeHalaman::Semua;
        c.siap = None; // susun ulang agar perubahan data terbaru ikut tercetak
        self.dialog_cetak = true;
        self.siapkan_cetak();
        // Pratinjau dimulai dari anak yang terakhir dilihat.
        let urutan = self.pratinjau_id.as_ref().and_then(|id| self.daftar_cetak().iter().position(|x| x == id));
        let c = &mut self.cetak_dlg;
        c.lihat = match (urutan, &c.siap) {
            (Some(i), Some(s)) => s.halaman.iter().position(|h| h.0 == i).unwrap_or(0),
            _ => 0,
        };
    }

    /// Susun lembar semua anak yang akan dicetak (hanya bila pilihan berubah).
    fn siapkan_cetak(&mut self) {
        let ids = self.daftar_cetak();
        let p = &self.simpan.pengaturan;
        let kunci = format!("{}|{:?}|{}|{}", ids.join(","), p.kertas, p.pakai_template_sendiri, p.template_sendiri);
        if self.cetak_dlg.siap.as_ref().is_some_and(|s| s.kunci == kunci) {
            return;
        }
        let Some(data) = &self.data else { return };
        let set: HashSet<String> = ids.iter().cloned().collect();
        let dokumen = dokumen_cetak(data, p, &self.simpan.ubahan, &set);
        let mut halaman = Vec::new();
        if let Ok(d) = &dokumen {
            for (i, x) in d.iter().enumerate() {
                for h in 0..pratinjau::jumlah_halaman(&self.ctx, x) {
                    halaman.push((i, h));
                }
            }
        }
        let nama_id: HashMap<String, String> = data.siswa.iter().map(|s| (s.id(), s.nama())).collect();
        let nama = ids.iter().map(|i| nama_id.get(i).cloned().unwrap_or_default()).collect();
        let c = &mut self.cetak_dlg;
        let total = halaman.len().max(1);
        c.lihat = c.lihat.min(total - 1);
        c.dari = 1;
        c.sampai = total as u32;
        c.siap = Some(SiapCetak { kunci, dokumen, halaman, nama });
    }

    /// PDF berisi halaman yang dipilih. Mengembalikan (isi PDF, jumlah halaman).
    fn buat_pdf(&self) -> Result<(Vec<u8>, usize), String> {
        let c = &self.cetak_dlg;
        let s = c.siap.as_ref().ok_or("Lembar belum siap.")?;
        let pilih = s.pilihan(c)?;
        let dok = s.dokumen.as_ref().map_err(|e| e.clone())?;
        Ok((pratinjau::ke_pdf_pilih(&self.ctx, dok, &|i| pilih.contains(&i))?, pilih.len()))
    }

    fn kirim_cetak(&mut self) {
        let p = &self.simpan.pengaturan;
        let c = &self.cetak_dlg;
        let opsi = OpsiCetak {
            printer: c.printer_pilih.clone(),
            salinan: c.salinan,
            susun: c.susun,
            sisi: c.sisi,
            kertas: if p.pakai_template_sendiri { None } else { Some(p.kertas) },
        };
        let hasil = self.buat_pdf().and_then(|(pdf, n)| {
            // Nama unik: di Windows pengiriman berjalan di latar, cetakan berikutnya tidak boleh menimpa file ini.
            let unik = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let path = std::env::temp_dir().join(format!("buku-induk-cetak-{}-{unik}.pdf", std::process::id()));
            std::fs::write(&path, &pdf).map_err(|e| format!("File cetak tidak bisa disiapkan: {e}"))?;
            let r = printer::kirim(&path, &opsi);
            if cfg!(unix) {
                // `lp` sudah menyalin isinya ke antrean cetak; data anak tidak ditinggal di folder sementara.
                let _ = std::fs::remove_file(&path);
            }
            r.map(|_| n)
        });
        match hasil {
            Ok(n) => {
                let c = &self.cetak_dlg;
                let label = c.printer_daftar.iter().find(|p| p.nama == c.printer_pilih).map(|p| p.label.clone()).unwrap_or_else(|| "printer".into());
                let salinan = if c.salinan > 1 { format!(" × {} salinan", c.salinan) } else { String::new() };
                let t = if printer::bisa_langsung() {
                    format!("{n} halaman{salinan} dikirim ke {label}")
                } else if c.printer_pilih.is_empty() {
                    "PDF dibuka untuk dicetak".to_string()
                } else {
                    format!("PDF dibuka — cetak ke {label} dari aplikasi PDF")
                };
                self.toast_baru(t, Nada::Sukses);
                self.dialog_cetak = false;
            }
            Err(e) => self.cetak_dlg.pesan = Some(e),
        }
    }

    fn simpan_pdf(&mut self) {
        let nama = format!("Buku Induk - {}.pdf", self.cakupan.teks());
        let Some(f) = rfd::FileDialog::new().set_file_name(crate::cetak::nama_file_aman(&nama)).add_filter("PDF", &["pdf"]).save_file()
        else {
            return;
        };
        match self.buat_pdf().and_then(|(pdf, n)| std::fs::write(&f, pdf).map(|_| n).map_err(|e| format!("PDF gagal disimpan: {e}"))) {
            Ok(n) => {
                self.toast_baru(format!("PDF {n} halaman tersimpan"), Nada::Sukses);
                self.dialog_cetak = false;
                let _ = open::that_detached(&f);
            }
            Err(e) => self.cetak_dlg.pesan = Some(e),
        }
    }

    /// Pasang daftar printer yang selesai dibaca, dan pilih printer utama bila pilihan lama tidak ada.
    fn terima_printer(&mut self, ctx: &egui::Context) {
        let c = &mut self.cetak_dlg;
        let Some(t) = &c.printer_muat else { return };
        match t.try_recv() {
            Ok(daftar) => {
                c.printer_daftar = daftar;
                c.printer_muat = None;
                if !c.printer_daftar.iter().any(|p| p.nama == c.printer_pilih) {
                    c.printer_pilih = c
                        .printer_daftar
                        .iter()
                        .find(|p| p.bawaan)
                        .or(c.printer_daftar.first())
                        .map(|p| p.nama.clone())
                        .unwrap_or_default();
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => c.printer_muat = None,
        }
    }

    pub(super) fn ui_dialog_cetak(&mut self, ctx: &egui::Context) {
        if !self.dialog_cetak {
            return;
        }
        self.siapkan_cetak();
        self.terima_printer(ctx);
        let langsung = printer::bisa_langsung();
        let deteksi = printer::bisa_deteksi();
        let mencari = self.cetak_dlg.printer_muat.is_some() && self.cetak_dlg.printer_daftar.is_empty();
        let pakai_sendiri = self.simpan.pengaturan.pakai_template_sendiri;
        let n_anak = self.daftar_cetak().len();
        let teks_cakupan = self.cakupan.teks();
        let pilihan = match &self.cetak_dlg.siap {
            Some(s) => s.pilihan(&self.cetak_dlg),
            None => Err("Lembar belum siap.".into()),
        };
        let tinggi_layar = ctx.content_rect().height();
        let gulir_atas = std::mem::take(&mut self.cetak_dlg.gulir_atas);
        let mut aksi: Option<u8> = None; // 1 = cetak, 2 = simpan PDF, 3 = tutup, 4 = file Word

        let r = egui::Modal::new(egui::Id::unique("dialog_cetak"))
            .frame(egui::Frame::default().fill(KARTU).corner_radius(CornerRadius::same(14)))
            .show(ctx, |ui| {
                let lebar = 720.0;
                ui.set_width(lebar);
                ui.spacing_mut().item_spacing.y = 0.0;

                // ---- Kepala
                egui::Frame::default().inner_margin(Margin { left: 22, right: 16, top: 16, bottom: 14 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        gradasi(ui.painter(), r, 10.0, UNGU, TEAL);
                        gambar_ikon("printer-minimalistic", Color32::WHITE, 22.0).paint_at(ui, Rect::from_center_size(r.center(), Vec2::splat(22.0)));
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(tebal("Cetak", 18.0));
                            ui.label(lembut(format!("{teks_cakupan}  ·  {n_anak} anak")));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if tombol_tutup(ui, "Tutup (Esc)").clicked() {
                                aksi = Some(3);
                            }
                        });
                    });
                });
                pemisah(ui);

                let KeadaanCetak {
                    printer_daftar,
                    printer_muat: _,
                    printer_pilih,
                    salinan,
                    susun,
                    sisi,
                    mode,
                    dari,
                    sampai,
                    rentang,
                    lihat,
                    tampil_pratinjau,
                    buka_salinan,
                    buka_cakupan,
                    buka_tata,
                    buka_info,
                    pesan: pesan_cetak,
                    bantuan,
                    gulir_atas: minta_gulir,
                    siap,
                } = &mut self.cetak_dlg;
                let total = siap.as_ref().map(|s| s.halaman.len()).unwrap_or(0);
                let printer_aktif = printer_daftar.iter().find(|p| p.nama == *printer_pilih).cloned();

                {
                    let g = egui::ScrollArea::vertical().id_salt("gulir_cetak").max_height((tinggi_layar - 190.0).max(300.0));
                    if gulir_atas { g.vertical_scroll_offset(0.0) } else { g }
                }.auto_shrink([false, true]).show(ui, |ui| {
                    egui::Frame::default().inner_margin(Margin::symmetric(22, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.set_width(lebar - 44.0);

                        if *bantuan {
                            egui::Frame::default()
                                .fill(INFO_MUDA)
                                .stroke(Stroke::new(1.0, INFO_GARIS))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ikon(ui, "question-circle", INFO, 18.0);
                                        ui.label(semi("Bantuan mencetak", 13.5));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if tautan(ui, "", "Tutup bantuan").clicked() {
                                                *bantuan = false;
                                            }
                                        });
                                    });
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    for t in [
                                        "Halaman dihitung dari semua lembar yang akan dicetak, berurutan per kelompok/rombel lalu abjad nama. Setiap anak biasanya 2 halaman.",
                                        "Lihat nomor halaman lewat tombol « ‹ › » di bawah pratinjau, lalu pakai Dari … sampai … atau Rentang halaman (mis. 1-4, 7).",
                                        "Lembar anak ini saja mencetak semua halaman anak yang sedang tampil di pratinjau.",
                                        "Susun per salinan: dicentang = 1-2-3, 1-2-3; tidak dicentang = 1-1, 2-2, 3-3.",
                                        "Printer offline? Pekerjaan cetak menunggu di antrean dan tercetak setelah printer menyala.",
                                        "PDF → Simpan sebagai PDF memakai pilihan halaman yang sama. PDF → Simpan sebagai File Word membuat file Word untuk dicetak dari Word.",
                                    ] {
                                        ui.horizontal_top(|ui| {
                                            ui.label(teks("•", 13.0).color(INFO));
                                            ui.add(egui::Label::new(teks(t, 13.0)).wrap());
                                        });
                                    }
                                });
                        }
                        if *bantuan {
                            ui.add_space(10.0);
                        }

                        // ---- Printer & kertas
                        kotak(ui, |ui| {
                            baris_isian(ui, "Printer", |ui| {
                                if !deteksi {
                                    ui.label(teks("PDF dibuka di aplikasi PDF komputer ini", 13.5));
                                } else if mencari {
                                    ui.add(egui::Spinner::new().size(14.0).color(PRIMER));
                                    ui.label(lembut("Mencari printer…").size(13.5));
                                } else if printer_daftar.is_empty() {
                                    ui.label(teks("Belum ada printer terpasang", 13.5).color(BAHAYA));
                                } else {
                                    let label = printer_aktif.as_ref().map(|p| p.label.clone()).unwrap_or_default();
                                    egui::ComboBox::from_id_salt("pilih_printer")
                                        .selected_text(sedang(label, 13.5))
                                        .width(300.0)
                                        .show_ui(ui, |ui| {
                                            for p in printer_daftar.iter() {
                                                let mut t = p.label.clone();
                                                if !p.lokasi.is_empty() {
                                                    t.push_str(&format!("  ({})", p.lokasi));
                                                }
                                                if p.bawaan {
                                                    t.push_str("  · utama");
                                                }
                                                if p.status != StatusPrinter::Siap {
                                                    t.push_str(&format!("  · {}", p.status.teks().trim_start_matches("Printer ")));
                                                }
                                                ui.selectable_value(printer_pilih, p.nama.clone(), sedang(t, 13.5));
                                            }
                                        });
                                    let (w, _) = warna_status(printer_aktif.as_ref().map(|p| p.status));
                                    titik_status(ui, w);
                                }
                            });
                            if let Some(p) = &printer_aktif {
                                let (w, ket) = warna_status(Some(p.status));
                                ui.horizontal(|ui| {
                                    ui.add_space(LEBAR_LABEL + 8.0);
                                    ui.add(egui::Label::new(teks(ket, 12.5).color(w)).wrap());
                                });
                            } else if deteksi && !mencari && printer_daftar.is_empty() {
                                let saran = if cfg!(windows) {
                                    "Tambahkan printer di Settings → Bluetooth & devices → Printers & scanners, atau simpan sebagai PDF."
                                } else {
                                    "Tambahkan printer di Pengaturan Sistem → Printer & Pemindai, atau simpan sebagai PDF."
                                };
                                ui.horizontal(|ui| {
                                    ui.add_space(LEBAR_LABEL + 8.0);
                                    ui.add(egui::Label::new(lembut(saran).size(12.5)).wrap());
                                });
                            }
                            if deteksi && !langsung && printer_aktif.is_some() {
                                // Windows: pengiriman masih lewat aplikasi PDF.
                                ui.horizontal(|ui| {
                                    ui.add_space(LEBAR_LABEL + 8.0);
                                    ui.add(egui::Label::new(lembut("PDF akan dibuka dulu; pilih printer ini di jendela cetak aplikasi PDF.").size(12.5)).wrap());
                                });
                            }
                            ui.add_space(2.0);
                            pemisah(ui);
                            ui.add_space(2.0);
                            baris_isian(ui, "Kertas", |ui| {
                                if pakai_sendiri {
                                    ui.label(teks("Mengikuti file Word bentuk lembar sendiri", 13.5));
                                } else {
                                    segmen(ui, &mut self.simpan.pengaturan.kertas, &[(Kertas::A4, "A4".into()), (Kertas::F4, "F4 / Folio".into())]);
                                }
                            });
                        });
                        ui.add_space(6.0);

                        // ---- Salinan & Halaman
                        lipat(ui, buka_salinan, "Salinan & Halaman", &ringkas_halaman(*salinan, &pilihan));
                        if *buka_salinan {
                            kotak(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    // Kiri: pratinjau kecil
                                    ui.allocate_ui_with_layout(Vec2::new(250.0, 0.0), Layout::top_down(Align::Center), |ui| {
                                        ui.set_width(250.0);
                                        egui::Frame::default().fill(LATAR_KERTAS).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(0, 14)).show(ui, |ui| {
                                            ui.set_width(250.0);
                                            let dok = siap.as_ref().and_then(|s| s.dokumen.as_ref().ok().map(|d| (s, d)));
                                            match (dok, *tampil_pratinjau) {
                                                (Some((s, d)), true) if total > 0 => {
                                                    let (i, h) = s.halaman[(*lihat).min(total - 1)];
                                                    pratinjau::tampilkan_halaman(ui, &d[i], h, 190.0);
                                                }
                                                _ => {
                                                    let (r, _) = ui.allocate_exact_size(Vec2::new(250.0, 269.0), Sense::hover());
                                                    let kertas = Rect::from_center_size(r.center(), Vec2::new(190.0, 269.0));
                                                    ui.painter().rect_filled(kertas, 4.0, KARTU);
                                                    let t = if *tampil_pratinjau { "Tidak ada halaman" } else { "Pratinjau disembunyikan" };
                                                    ui.painter().text(kertas.center(), Align2::CENTER_CENTER, t, huruf(FONT_SEDANG, 12.5), TEKS_PUDAR);
                                                }
                                            }
                                        });
                                        // Navigasi halaman
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let ada = total > 0;
                                            let awal = ada && *lihat > 0;
                                            let akhir = ada && *lihat + 1 < total;
                                            if ui.add_enabled(awal, tombol_nav("«")).on_hover_text("Halaman pertama").clicked() {
                                                *lihat = 0;
                                            }
                                            if ui.add_enabled(awal, tombol_nav("‹")).on_hover_text("Halaman sebelumnya").clicked() {
                                                *lihat -= 1;
                                            }
                                            let (r, _) = ui.allocate_exact_size(Vec2::new(110.0, 28.0), Sense::hover());
                                            let t = if ada { format!("{} dari {total}", *lihat + 1) } else { "0 dari 0".into() };
                                            ui.painter().text(r.center(), Align2::CENTER_CENTER, t, huruf(FONT_SEDANG, 13.0), TEKS_SEDANG);
                                            if ui.add_enabled(akhir, tombol_nav("›")).on_hover_text("Halaman berikutnya").clicked() {
                                                *lihat += 1;
                                            }
                                            if ui.add_enabled(akhir, tombol_nav("»")).on_hover_text("Halaman terakhir").clicked() {
                                                *lihat = total - 1;
                                            }
                                        });
                                        if let Some(s) = siap.as_ref().filter(|_| total > 0) {
                                            let (i, h) = s.halaman[(*lihat).min(total - 1)];
                                            let n_hal = s.halaman.iter().filter(|x| x.0 == i).count();
                                            ui.add(egui::Label::new(semi(s.nama.get(i).cloned().unwrap_or_default(), 12.5)).truncate());
                                            ui.label(lembut(format!("Lembar anak ke-{}  ·  halaman {} dari {n_hal}", i + 1, h + 1)).size(12.0));
                                        }
                                        ui.checkbox(tampil_pratinjau, teks("Tampilkan pratinjau", 13.0));
                                    });
                                    ui.add_space(14.0);

                                    // Kanan: salinan & halaman
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(Vec2::new(70.0, 28.0), Layout::left_to_right(Align::Center), |ui| {
                                                ui.set_min_width(70.0);
                                                ui.label(sedang("Salinan", 13.5));
                                            });
                                            ui.add(egui::DragValue::new(salinan).range(1..=99).speed(0.1));
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(74.0);
                                            ui.add_enabled(*salinan > 1, egui::Checkbox::new(susun, teks("Susun per salinan", 13.0)))
                                                .on_hover_text("Dicentang: 1-2-3, 1-2-3. Tidak dicentang: 1-1, 2-2, 3-3.");
                                        });
                                        ui.add_space(6.0);
                                        ui.label(sedang("Halaman", 13.5));
                                        if radio(ui, *mode == ModeHalaman::Semua, &format!("Semua  ({total} halaman)")) {
                                            *mode = ModeHalaman::Semua;
                                        }
                                        if radio(ui, *mode == ModeHalaman::IniSaja, &format!("Halaman yang tampil  (halaman {})", (*lihat + 1).min(total.max(1)))) {
                                            *mode = ModeHalaman::IniSaja;
                                        }
                                        let nama_ini = siap
                                            .as_ref()
                                            .and_then(|s| s.halaman.get(*lihat).and_then(|h| s.nama.get(h.0)))
                                            .map(|n| n.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
                                            .unwrap_or_default();
                                        if radio(ui, *mode == ModeHalaman::AnakIni, &format!("Lembar anak ini saja  ({nama_ini})")) {
                                            *mode = ModeHalaman::AnakIni;
                                        }
                                        ui.horizontal(|ui| {
                                            if radio(ui, *mode == ModeHalaman::DariSampai, "Dari") {
                                                *mode = ModeHalaman::DariSampai;
                                            }
                                            let maks = total.max(1) as u32;
                                            if ui.add(egui::DragValue::new(dari).range(1..=maks).speed(0.2)).changed() {
                                                *mode = ModeHalaman::DariSampai;
                                            }
                                            ui.label(teks("sampai", 13.5));
                                            if ui.add(egui::DragValue::new(sampai).range(1..=maks).speed(0.2)).changed() {
                                                *mode = ModeHalaman::DariSampai;
                                            }
                                        });
                                        if radio(ui, *mode == ModeHalaman::Rentang, "Rentang halaman") {
                                            *mode = ModeHalaman::Rentang;
                                        }
                                        ui.horizontal(|ui| {
                                            ui.add_space(26.0);
                                            let r = ui.add(TextEdit::singleline(rentang).hint_text("mis. 1-4, 7, 9-12").desired_width(220.0).margin(Margin::symmetric(8, 5)));
                                            if r.gained_focus() || r.changed() {
                                                *mode = ModeHalaman::Rentang;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(26.0);
                                            ui.add(egui::Label::new(lembut("Pisahkan dengan koma. Setiap anak biasanya 2 halaman.").size(12.0)).wrap());
                                        });
                                    });
                                });
                            });
                        }
                        ui.add_space(2.0);
                        pemisah(ui);

                        // ---- Yang dicetak
                        lipat(ui, buka_cakupan, "Yang dicetak", &format!("{teks_cakupan}  ·  {n_anak} anak"));
                        if *buka_cakupan {
                            kotak(ui, |ui| {
                                ui.label(lembut("Pilih semua anak, satu kelompok, satu rombel, atau anak yang dicentang di Data Anak."));
                                if let Some(data) = &self.data {
                                    pilih_cakupan(ui, "cakupan_dialog", &mut self.cakupan, data, &self.terpilih, true, 360.0);
                                }
                            });
                        }
                        pemisah(ui);

                        // ---- Tata letak
                        let teks_sisi = match *sisi {
                            Sisi::Satu => "Satu sisi",
                            Sisi::TepiPanjang => "Bolak-balik, balik di tepi panjang",
                            Sisi::TepiPendek => "Bolak-balik, balik di tepi pendek",
                        };
                        lipat(ui, buka_tata, "Tata letak", teks_sisi);
                        if *buka_tata {
                            kotak(ui, |ui| {
                                baris_isian(ui, "Sisi kertas", |ui| {
                                    segmen(
                                        ui,
                                        sisi,
                                        &[(Sisi::Satu, "Satu sisi".into()), (Sisi::TepiPanjang, "Bolak-balik".into()), (Sisi::TepiPendek, "Balik tepi pendek".into())],
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.add_space(LEBAR_LABEL + 8.0);
                                    ui.add(
                                        egui::Label::new(lembut("Bolak-balik hanya berlaku jika printer bisa mencetak dua sisi. Lembar buku induk satu anak (2 halaman) jadi satu kertas.").size(12.5))
                                            .wrap(),
                                    );
                                });
                            });
                        }
                        pemisah(ui);

                        // ---- Info printer
                        let ringkas_info = printer_aktif.as_ref().map(|p| p.label.clone()).unwrap_or_else(|| "-".into());
                        lipat(ui, buka_info, "Info printer", &ringkas_info);
                        if *buka_info {
                            kotak(ui, |ui| match &printer_aktif {
                                Some(p) => {
                                    baris_info(ui, "Nama", &p.label, LEBAR_LABEL);
                                    baris_info(ui, "Nama antrean", &p.nama, LEBAR_LABEL);
                                    baris_info(ui, "Lokasi", &p.lokasi, LEBAR_LABEL);
                                    baris_info(ui, "Status", p.status.teks(), LEBAR_LABEL);
                                    baris_info(ui, "Printer utama", if p.bawaan { "Ya" } else { "Tidak" }, LEBAR_LABEL);
                                }
                                None => {
                                    ui.label(lembut("Belum ada printer yang dipilih."));
                                }
                            });
                        }
                        if pakai_sendiri {
                            ui.add_space(8.0);
                            pesan(ui, Nada::Info, "Memakai bentuk lembar sendiri: gambar atau logo dari Word belum ikut tercetak. Untuk hasil persis Word, pakai PDF → Simpan sebagai File Word.");
                        }
                    });
                });

                // ---- Kaki
                pemisah(ui);
                egui::Frame::default().inner_margin(Margin::symmetric(22, 14)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(e) = pesan_cetak.as_ref() {
                        pesan_judul(ui, Nada::Bahaya, "Belum berhasil", e.clone());
                    } else if let Err(e) = &pilihan {
                        pesan(ui, Nada::Peringatan, e.clone());
                    }
                    ui.horizontal(|ui| {
                        let b = egui::Button::image(gambar_ikon("question-circle", if *bantuan { INFO } else { TEKS_SEDANG }, 18.0))
                            .fill(if *bantuan { INFO_MUDA } else { KARTU })
                            .stroke(Stroke::new(1.0, if *bantuan { INFO_GARIS } else { GARIS_TEGAS }))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::splat(34.0));
                        if ui
                            .add(b)
                            .on_hover_text(if *bantuan { "Tutup bantuan" } else { "Bantuan mencetak" })
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            *bantuan = !*bantuan;
                            if *bantuan {
                                ui.ctx().request_repaint();
                                *minta_gulir = true;
                            }
                        }
                        let ada = pilihan.is_ok();
                        let tombol_pdf = egui::Button::image_and_text(gambar_ikon("download-minimalistic", TEKS_SEDANG, 16.0), sedang("PDF", 13.5).color(TEKS_SEDANG))
                            .fill(KARTU)
                            .stroke(Stroke::new(1.0, GARIS_TEGAS))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 36.0));
                        egui::containers::menu::MenuButton::from_button(tombol_pdf).ui(ui, |ui| {
                            ui.set_min_width(220.0);
                            if ui.add_enabled(ada, egui::Button::image_and_text(gambar_ikon("download-minimalistic", TEKS_SEDANG, 16.0), sedang("Simpan sebagai PDF…", 13.5))).clicked() {
                                aksi = Some(2);
                            }
                            if ui.add_enabled(n_anak > 0, egui::Button::image_and_text(gambar_ikon("file-text", TEKS_SEDANG, 16.0), sedang("Simpan sebagai File Word", 13.5))).clicked() {
                                aksi = Some(4);
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let siap_cetak = ada && (!langsung || !printer_pilih.is_empty());
                            if ui.add_enabled_ui(siap_cetak, |ui| tombol(ui, JenisTombol::Utama, "printer-minimalistic", "Cetak")).inner.clicked() {
                                aksi = Some(1);
                            }
                            if tombol(ui, JenisTombol::Sekunder, "", "Batal").clicked() {
                                aksi = Some(3);
                            }
                            if let Ok(p) = &pilihan {
                                let kali = if *salinan > 1 { format!(" × {salinan}") } else { String::new() };
                                ui.label(lembut(format!("{} halaman{kali}", p.len())));
                            }
                        });
                    });
                });
            });
        if r.should_close() && aksi.is_none() {
            aksi = Some(3);
        }
        match aksi {
            Some(1) => {
                self.cetak_dlg.pesan = None;
                self.kirim_cetak();
            }
            Some(2) => {
                self.cetak_dlg.pesan = None;
                self.simpan_pdf();
            }
            Some(3) => self.dialog_cetak = false,
            Some(4) => {
                self.dialog_cetak = false;
                self.halaman = Halaman::Cetak;
                self.buat_dokumen();
            }
            _ => {}
        }
    }
}

const LEBAR_LABEL: f32 = 90.0;

fn ringkas_halaman(salinan: u32, pilihan: &Result<BTreeSet<usize>, String>) -> String {
    let hal = match pilihan {
        Ok(p) => format!("{} halaman", p.len()),
        Err(_) => "Pilihan halaman belum benar".into(),
    };
    format!("{salinan} salinan  ·  {hal}")
}

/// (warna, keterangan) untuk status printer.
fn warna_status(s: Option<StatusPrinter>) -> (Color32, &'static str) {
    match s {
        Some(StatusPrinter::Siap) => (SUKSES, "Printer siap."),
        Some(StatusPrinter::Sibuk) => (PERINGATAN, "Printer sedang mencetak. Pekerjaan baru menunggu giliran."),
        Some(StatusPrinter::Offline) => (BAHAYA, "Printer sedang offline. Pekerjaan cetak akan menunggu di antrean sampai printer menyala."),
        Some(StatusPrinter::Nonaktif) => (BAHAYA, "Printer dijeda atau dinonaktifkan. Aktifkan dulu di pengaturan printer agar bisa mencetak."),
        None => (TEKS_PUDAR, ""),
    }
}

fn titik_status(ui: &mut egui::Ui, warna: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, warna);
}

/// Kotak abu lembut berisi satu bagian jendela.
fn kotak(ui: &mut egui::Ui, isi: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(PERMUKAAN)
        .stroke(Stroke::new(1.0, GARIS))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            isi(ui)
        });
}

/// Baris "Label   [isian]".
fn baris_isian(ui: &mut egui::Ui, label: &str, isi: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(LEBAR_LABEL, 32.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(LEBAR_LABEL);
            ui.label(sedang(label, 13.5));
        });
        isi(ui);
    });
}

/// Judul bagian yang bisa dibuka-tutup, dengan ringkasan di bawahnya (seperti jendela cetak macOS).
fn lipat(ui: &mut egui::Ui, buka: &mut bool, judul: &str, ringkas: &str) {
    ui.add_space(4.0);
    let r = ui
        .horizontal(|ui| {
            ikon(ui, if *buka { "alt-arrow-down" } else { "alt-arrow-right" }, TEKS_LEMBUT, 16.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(semi(judul, 14.5));
                if !ringkas.is_empty() {
                    ui.label(lembut(ringkas).size(12.5));
                }
            });
        })
        .response;
    let kotak = Rect::from_min_max(r.rect.min - Vec2::new(4.0, 4.0), Pos2::new(ui.max_rect().right(), r.rect.bottom() + 4.0));
    let k = ui.interact(kotak, ui.scope_id().with(("lipat", judul)), Sense::click());
    if k.hovered() {
        ui.painter().rect_filled(kotak, 6.0, Color32::from_black_alpha(6));
    }
    if k.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *buka = !*buka;
    }
    ui.add_space(4.0);
}

/// Pilihan radio kecil. Mengembalikan true bila diklik.
fn radio(ui: &mut egui::Ui, dipilih: bool, label: &str) -> bool {
    let r = ui
        .horizontal(|ui| {
            let (c, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            if dipilih {
                ui.painter().circle_filled(c.center(), 8.5, PRIMER);
                ui.painter().circle_filled(c.center(), 3.2, Color32::WHITE);
            } else {
                ui.painter().circle(c.center(), 7.75, KARTU, Stroke::new(1.5, GARIS_TEGAS));
            }
            ui.label(teks(label, 13.5).color(if dipilih { TEKS } else { TEKS_SEDANG }));
        })
        .response;
    ui.interact(r.rect, ui.scope_id().with(("radio", label)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn tombol_nav(t: &str) -> egui::Button<'static> {
    egui::Button::new(semi(t, 15.0).color(TEKS_SEDANG))
        .fill(KARTU)
        .stroke(Stroke::new(1.0, GARIS_TEGAS))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(30.0, 28.0))
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn rentang_halaman() {
        assert_eq!(baca_rentang("2, 5-8", 10).unwrap().into_iter().collect::<Vec<_>>(), vec![1, 4, 5, 6, 7]);
        assert_eq!(baca_rentang("9-", 10).unwrap().len(), 2);
        assert_eq!(baca_rentang("3–4", 10).unwrap().len(), 2);
        assert!(baca_rentang("11", 10).is_err());
        assert!(baca_rentang("5-2", 10).is_err());
        assert!(baca_rentang("abc", 10).is_err());
        assert!(baca_rentang(" ", 10).is_err());
    }
}
