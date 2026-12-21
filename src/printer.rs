//! Cetak langsung ke printer.
//!
//! macOS & Linux: lewat CUPS (`lpstat` untuk daftar printer, `lp` untuk mengirim).
//! Windows: daftar printer dari sistem (Win32_Printer); PDF dibuka dengan aplikasi PDF bawaan
//! untuk dicetak dari sana.

use std::path::Path;
use std::process::Command;

use crate::isian::Kertas;

#[derive(Clone, Debug, PartialEq)]
pub struct Printer {
    /// Nama antrean CUPS, mis. `EPSON_L8050_Series`.
    pub nama: String,
    /// Nama yang enak dibaca, mis. `EPSON L8050 Series`.
    pub label: String,
    pub bawaan: bool,
    /// Lokasi yang diisi di pengaturan printer (boleh kosong).
    pub lokasi: String,
    pub status: StatusPrinter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StatusPrinter {
    Siap,
    Sibuk,
    Offline,
    Nonaktif,
}

impl StatusPrinter {
    pub fn teks(self) -> &'static str {
        match self {
            StatusPrinter::Siap => "Printer siap",
            StatusPrinter::Sibuk => "Printer sedang mencetak",
            StatusPrinter::Offline => "Printer sedang offline",
            StatusPrinter::Nonaktif => "Printer dinonaktifkan",
        }
    }
}

/// Apakah komputer ini bisa mengirim langsung ke printer (CUPS tersedia). Diperiksa sekali saja.
pub fn bisa_langsung() -> bool {
    static ADA: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ADA.get_or_init(|| cfg!(unix) && Command::new("lpstat").arg("-r").output().is_ok())
}

/// Apakah daftar printer bisa dibaca (CUPS di macOS/Linux, atau Windows).
pub fn bisa_deteksi() -> bool {
    cfg!(windows) || bisa_langsung()
}

/// Daftar printer yang terpasang. Bisa memakan waktu (di Windows ± 1 detik): panggil di luar UI.
pub fn daftar() -> Vec<Printer> {
    #[cfg(windows)]
    return daftar_windows();
    #[cfg(not(windows))]
    daftar_cups()
}

#[cfg(windows)]
fn daftar_windows() -> Vec<Printer> {
    use std::os::windows::process::CommandExt;
    let skrip = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
        ConvertTo-Json -Compress -InputObject @(Get-CimInstance Win32_Printer | \
        Select-Object Name, Default, WorkOffline, PrinterStatus, Location)";
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", skrip])
        .creation_flags(0x0800_0000) // tanpa jendela konsol
        .output()
        .map(|o| urai_windows(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Urai keluaran Win32_Printer (JSON: satu objek atau daftar). Printer utama diletakkan paling atas.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn urai_windows(json: &str) -> Vec<Printer> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json.trim().trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    let isi = match v {
        serde_json::Value::Array(a) => a,
        o @ serde_json::Value::Object(_) => vec![o],
        _ => Vec::new(),
    };
    let mut hasil: Vec<Printer> = isi
        .iter()
        .filter_map(|p| {
            let nama = p.get("Name")?.as_str()?.trim().to_string();
            if nama.is_empty() {
                return None;
            }
            // PrinterStatus: 3 siap, 4 mencetak, 5 pemanasan, 6 dihentikan, 7 offline.
            let kode = p.get("PrinterStatus").and_then(|k| k.as_u64()).unwrap_or(3);
            let status = if p.get("WorkOffline").and_then(|b| b.as_bool()).unwrap_or(false) || kode == 7 {
                StatusPrinter::Offline
            } else if kode == 6 {
                StatusPrinter::Nonaktif
            } else if kode == 4 || kode == 5 {
                StatusPrinter::Sibuk
            } else {
                StatusPrinter::Siap
            };
            Some(Printer {
                label: nama.clone(),
                nama,
                bawaan: p.get("Default").and_then(|b| b.as_bool()).unwrap_or(false),
                lokasi: p.get("Location").and_then(|l| l.as_str()).unwrap_or("").trim().to_string(),
                status,
            })
        })
        .collect();
    hasil.sort_by_key(|p| !p.bawaan);
    hasil
}

#[cfg(not(windows))]
fn daftar_cups() -> Vec<Printer> {
    if !bisa_langsung() {
        return Vec::new();
    }
    let jalankan = |arg: &[&str]| {
        Command::new("lpstat")
            .args(arg)
            .env("LANG", "C")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default()
    };
    let bawaan = jalankan(&["-d"])
        .lines()
        .find_map(|b| b.split_once(':').map(|(_, n)| n.trim().to_string()))
        .unwrap_or_default();
    urai_lpstat(&jalankan(&["-l", "-p"]), &bawaan)
}

/// Baca keluaran `lpstat -l -p` menjadi daftar printer.
#[cfg_attr(windows, allow(dead_code))]
fn urai_lpstat(keluaran: &str, bawaan: &str) -> Vec<Printer> {
    let mut daftar: Vec<Printer> = Vec::new();
    for baris in keluaran.lines() {
        if let Some(sisa) = baris.strip_prefix("printer ") {
            let Some(nama) = sisa.split_whitespace().next() else { continue };
            let status = if sisa.contains("disabled") {
                StatusPrinter::Nonaktif
            } else if sisa.contains("now printing") {
                StatusPrinter::Sibuk
            } else {
                StatusPrinter::Siap
            };
            daftar.push(Printer {
                label: nama.replace('_', " "),
                bawaan: nama == bawaan,
                nama: nama.to_string(),
                lokasi: String::new(),
                status,
            });
            continue;
        }
        let Some(p) = daftar.last_mut() else { continue };
        let b = baris.trim();
        if let Some(v) = b.strip_prefix("Description:") {
            if !v.trim().is_empty() {
                p.label = v.trim().to_string();
            }
        } else if let Some(v) = b.strip_prefix("Location:") {
            p.lokasi = v.trim().to_string();
        } else if let Some(v) = b.strip_prefix("Alerts:") {
            if v.contains("offline") && p.status == StatusPrinter::Siap {
                p.status = StatusPrinter::Offline;
            }
        }
    }
    daftar
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub enum Sisi {
    #[default]
    Satu,
    TepiPanjang,
    TepiPendek,
}

pub struct OpsiCetak {
    pub printer: String,
    pub salinan: u32,
    /// Susun per salinan (1,2,3, 1,2,3) atau per halaman (1,1, 2,2, 3,3).
    pub susun: bool,
    pub sisi: Sisi,
    pub kertas: Option<Kertas>,
}

/// Kirim file PDF ke printer. Mengembalikan pesan dari sistem cetak (mis. nomor antrean).
pub fn kirim(pdf: &Path, o: &OpsiCetak) -> Result<String, String> {
    if !cfg!(unix) {
        open::that(pdf).map_err(|e| format!("PDF tidak bisa dibuka: {e}"))?;
        return Ok("PDF dibuka. Cetak dari aplikasi PDF yang muncul.".into());
    }
    let mut c = Command::new("lp");
    c.env("LANG", "C");
    if !o.printer.is_empty() {
        c.args(["-d", &o.printer]);
    }
    c.args(["-n", &o.salinan.clamp(1, 99).to_string()]);
    c.args(["-t", "Buku Induk"]);
    c.args(["-o", if o.susun { "collate=true" } else { "collate=false" }]);
    c.args([
        "-o",
        match o.sisi {
            Sisi::Satu => "sides=one-sided",
            Sisi::TepiPanjang => "sides=two-sided-long-edge",
            Sisi::TepiPendek => "sides=two-sided-short-edge",
        },
    ]);
    match o.kertas {
        Some(Kertas::A4) => {
            c.args(["-o", "media=A4"]);
        }
        Some(Kertas::F4) => {
            c.args(["-o", "media=Custom.215x330mm"]);
        }
        None => {}
    }
    c.arg(pdf);
    let hasil = c.output().map_err(|e| format!("Sistem cetak tidak bisa dijalankan: {e}"))?;
    if hasil.status.success() {
        Ok(String::from_utf8_lossy(&hasil.stdout).trim().to_string())
    } else {
        let pesan = String::from_utf8_lossy(&hasil.stderr).trim().to_string();
        Err(if pesan.is_empty() { "Printer menolak pekerjaan cetak.".into() } else { format!("Printer menolak: {pesan}") })
    }
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn baca_win32_printer() {
        let banyak = r#"[{"Name":"Microsoft Print to PDF","Default":false,"WorkOffline":false,"PrinterStatus":3,"Location":null},
            {"Name":"EPSON L3210 Series","Default":true,"WorkOffline":false,"PrinterStatus":3,"Location":"Ruang TU"},
            {"Name":"Canon G2010","Default":false,"WorkOffline":true,"PrinterStatus":3,"Location":""},
            {"Name":"HP Kantor","Default":false,"WorkOffline":false,"PrinterStatus":4,"Location":""}]"#;
        let d = urai_windows(banyak);
        assert_eq!(d.len(), 4);
        assert_eq!(d[0].nama, "EPSON L3210 Series");
        assert!(d[0].bawaan && d[0].status == StatusPrinter::Siap && d[0].lokasi == "Ruang TU");
        assert_eq!(d.iter().find(|p| p.nama == "Canon G2010").unwrap().status, StatusPrinter::Offline);
        assert_eq!(d.iter().find(|p| p.nama == "HP Kantor").unwrap().status, StatusPrinter::Sibuk);
        // Satu printer saja: PowerShell bisa mengeluarkan objek, bukan daftar.
        let satu = urai_windows("\u{feff}{\"Name\":\"Brother DCP\",\"Default\":true,\"PrinterStatus\":7}\r\n");
        assert_eq!(satu.len(), 1);
        assert_eq!(satu[0].status, StatusPrinter::Offline);
        assert!(urai_windows("").is_empty());
    }

    #[test]
    fn baca_lpstat() {
        let k = "printer EPSON_L120_Series is idle.  enabled since Sat Dec  5 02:48:55 2026\n\tDescription: EPSON L120 Series\n\tAlerts: offline-report\n\tLocation: \nprinter EPSON_L8050_Series now printing EPSON_L8050_Series-12.  enabled since x\n\tDescription: EPSON L8050 Series\n\tAlerts: none\n\tLocation: Booth\nprinter Lama disabled since x -\n";
        let d = urai_lpstat(k, "EPSON_L8050_Series");
        assert_eq!(d.len(), 3);
        assert_eq!(d[0].status, StatusPrinter::Offline);
        assert_eq!(d[0].label, "EPSON L120 Series");
        assert!(d[1].bawaan);
        assert_eq!(d[1].lokasi, "Booth");
        assert_eq!(d[1].status, StatusPrinter::Sibuk);
        assert_eq!(d[2].status, StatusPrinter::Nonaktif);
    }
}
