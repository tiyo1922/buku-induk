// Sembunyikan jendela konsol di Windows untuk versi rilis.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cadangan;
mod cetak;
mod docx;
mod excel;
mod foto;
mod isian;
mod logo;
mod pembaruan;
mod pratinjau;
mod riwayat;
mod printer;
mod tema;
mod template;
mod tulis_excel;

use std::collections::HashMap;
use std::path::PathBuf;

/// Mode baris perintah (tanpa tampilan), berguna untuk uji cepat:
///   buku_induk cetak <file.xlsx> <folder-hasil> [satu|kelompok|rombel|siswa]
///   buku_induk pdf <file.xlsx> <file.pdf>
fn mode_perintah(args: &[String]) -> Option<i32> {
    // Ikon aplikasi sebagai PNG: buku_induk ikon <ukuran> <file.png>  (dipakai mac/buat-app.sh)
    if args.get(1).map(String::as_str) == Some("svg-png") {
        // buku_induk svg-png <file.svg> <lebar> <tinggi> <file.png>
        let (Some(svg), Some(l), Some(t), Some(f)) = (args.get(2), args.get(3).and_then(|v| v.parse().ok()), args.get(4).and_then(|v| v.parse().ok()), args.get(5)) else {
            return Some(2);
        };
        let hasil = std::fs::read(svg).map_err(|e| e.to_string()).and_then(|b| logo::svg_ke_png(&b, l, t, std::path::Path::new(f)));
        return Some(match hasil {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    if args.get(1).map(String::as_str) == Some("ikon-ico") {
        // Buat ulang assets/logo/clira.ico: buku_induk ikon-ico assets/logo/clira.ico
        let Some(f) = args.get(2) else { return Some(2) };
        return Some(match logo::ico(logo::IKON_SVG).and_then(|b| std::fs::write(f, b).map_err(|e| e.to_string())) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    if args.get(1).map(String::as_str) == Some("ikon") {
        let (Some(u), Some(f)) = (args.get(2).and_then(|u| u.parse().ok()), args.get(3)) else { return Some(2) };
        return Some(match logo::simpan_png(logo::IKON_SVG, u, std::path::Path::new(f)) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    if args.get(1).map(String::as_str) == Some("impor-foto") {
        // Pasang foto dari folder: buku_induk impor-foto <file.xlsx> <folder-foto>
        let (Some(x), Some(dir)) = (args.get(2), args.get(3)) else { return Some(2) };
        return Some(match excel::baca_excel(&PathBuf::from(x)) {
            Ok(d) => {
                let h = foto::cocokkan_folder(&PathBuf::from(dir), &d);
                for (id, f) in &h.cocok {
                    match foto::simpan(id, f) {
                        Ok(()) => println!("  {id} <- {}", f.display()),
                        Err(e) => eprintln!("  {e}"),
                    }
                }
                println!("{} cocok, {} tidak cocok", h.cocok.len(), h.tidak_cocok.len());
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    // Uji menulis ke Excel: buku_induk ubah-excel <xlsx> <nipd> <kunci kolom> <nilai>
    if args.get(1).map(String::as_str) == Some("ubah-excel") && args.len() >= 6 {
        let path = std::path::PathBuf::from(&args[2]);
        let d = excel::baca_excel(&path).unwrap_or_else(|e| panic!("{e}"));
        let s = d.siswa.iter().find(|s| s.ambil(&["NIPD"]) == args[3]).expect("anak tidak ditemukan");
        let k = excel::normalisasi_kunci(&args[4]);
        let kolom = *d.sel_kolom.get(&k).expect("kolom tidak ditemukan");
        let sel = [tulis_excel::Sel { baris: s.baris, kolom, nilai: args[5].clone() }];
        let salinan = tulis_excel::simpan(&path, &d.lembar, &sel, &path.with_extension("salinan")).unwrap_or_else(|e| panic!("{e}"));
        println!("Tersimpan. Salinan asli: {}", salinan.display());
        return Some(0);
    }
    if args.get(1).map(String::as_str) == Some("kolom") {
        // Uji cepat: daftar kolom yang terbaca dari file Excel.
        return Some(match args.get(2).map(|f| excel::baca_excel(&PathBuf::from(f))) {
            Some(Ok(d)) => {
                println!("{} anak, {} kolom:", d.siswa.len(), d.kolom.len());
                for k in &d.kolom {
                    println!("  {:<45} -> {}", k.label, k.kunci);
                }
                for (_, l) in excel::kolom_hilang(&d) {
                    println!("  (tidak ada) {l}");
                }
                0
            }
            Some(Err(e)) => {
                eprintln!("{e}");
                1
            }
            None => 2,
        });
    }
    if args.get(1).map(String::as_str) == Some("pdf") {
        return Some(perintah_pdf(args));
    }
    if args.get(1).map(String::as_str) != Some("cetak") {
        return None;
    }
    let (Some(excel), Some(folder)) = (args.get(2), args.get(3)) else {
        eprintln!("Pemakaian: buku_induk cetak <file.xlsx> <folder-hasil> [satu|kelompok|rombel|siswa]");
        return Some(2);
    };
    let data = match excel::baca_excel(&PathBuf::from(excel)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return Some(1);
        }
    };
    let mut p = isian::Pengaturan::default();
    p.mode_cetak = match args.get(4).map(String::as_str) {
        Some("satu") => isian::ModeCetak::SatuFile,
        Some("siswa") => isian::ModeCetak::PerSiswa,
        Some("rombel") => isian::ModeCetak::PerRombel,
        _ => isian::ModeCetak::PerKelompok,
    };
    let semua = data.siswa.iter().map(|s| s.id()).collect();
    match cetak::cetak(&data, &p, &HashMap::new(), &semua, &PathBuf::from(folder)) {
        Ok(h) => {
            println!("{} siswa → {} file:", h.jumlah_siswa, h.file.len());
            for f in &h.file {
                println!("  {}", f.display());
            }
            Some(0)
        }
        Err(e) => {
            eprintln!("{e}");
            Some(1)
        }
    }
}

/// Buat PDF siap cetak berisi semua anak di file Excel.
fn perintah_pdf(args: &[String]) -> i32 {
    let (Some(excel), Some(keluar)) = (args.get(2), args.get(3)) else {
        eprintln!("Pemakaian: buku_induk pdf <file.xlsx> <file.pdf>");
        return 2;
    };
    let hasil = excel::baca_excel(&PathBuf::from(excel)).and_then(|data| {
        let p = isian::Pengaturan::default();
        let semua = data.siswa.iter().map(|s| s.id()).collect();
        let dokumen = cetak::dokumen_cetak(&data, &p, &HashMap::new(), &semua)?;
        let ctx = eframe::egui::Context::default();
        tema::pasang_font(&ctx);
        let mut pdf = None;
        let mut o = ctx.run_ui(eframe::egui::RawInput::default(), |ui| pdf = Some(pratinjau::ke_pdf(ui.ctx(), &dokumen)));
        o.textures_delta.clear();
        let pdf = pdf.unwrap_or_else(|| Err("PDF tidak terbuat".into()))?;
        std::fs::write(keluar, &pdf).map_err(|e| e.to_string())?;
        Ok(dokumen.len())
    });
    match hasil {
        Ok(n) => {
            println!("{n} anak → {keluar}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(kode) = mode_perintah(&args) {
        std::process::exit(kode);
    }

    // File Excel yang dibuka lewat "Buka dengan" / diseret ke ikon aplikasi.
    let file_awal = args.get(1).map(PathBuf::from).filter(|p| p.is_file());

    let opsi = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CLIRA — Buku Induk Anak Didik")
            .with_inner_size([1320.0, 860.0])
            .with_maximized(true)
            .with_min_inner_size([980.0, 640.0])
            .with_drag_and_drop(true)
            .with_icon(logo::ikon_jendela().unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        // Nama ini juga nama folder data (pengaturan tersimpan). Jangan diganti, agar data lama tetap terbaca.
        "Buku Induk Anak Didik",
        opsi,
        Box::new(move |cc| Ok(Box::new(app::AppBukuInduk::new(cc, file_awal)))),
    )
}
