//! Menyimpan perubahan isi sel ke file Excel (.xlsx) yang sudah ada.
//!
//! Hanya sel yang diubah yang ditulis ulang; isi lain, format, lebar kolom, dan sheet
//! lain dibiarkan persis seperti aslinya. Belum bisa menambah kolom baru.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Satu sel yang akan diubah. `baris` & `kolom` mulai dari 0 (A1 = 0,0).
#[derive(Clone, Debug)]
pub struct Sel {
    pub baris: u32,
    pub kolom: u32,
    pub nilai: String,
}

/// File kunci yang dibuat Microsoft Excel/LibreOffice saat file sedang dibuka.
pub fn sedang_dibuka(path: &Path) -> bool {
    let (Some(dir), Some(nama)) = (path.parent(), path.file_name().map(|n| n.to_string_lossy().into_owned())) else {
        return false;
    };
    let mut calon = vec![format!("~${nama}"), format!(".~lock.{nama}#")];
    if let Some(sisa) = nama.get(2..) {
        calon.push(format!("~${sisa}"));
    }
    calon.iter().any(|c| dir.join(c).exists())
}

/// Tulis perubahan ke `path`. Sebelum diubah, file asli disalin ke `folder_salinan`.
/// Mengembalikan lokasi salinan file asli.
pub fn simpan(path: &Path, lembar: &str, sel: &[Sel], folder_salinan: &Path) -> Result<PathBuf, String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) {
        return Err("Hanya file .xlsx yang bisa diubah. Simpan dulu file ini sebagai .xlsx di Excel.".into());
    }
    if sedang_dibuka(path) {
        return Err("File Excel ini sedang dibuka. Tutup dulu di Excel, lalu coba lagi.".into());
    }
    let asli = std::fs::read(path).map_err(|e| format!("File Excel tidak bisa dibaca: {e}"))?;
    let baru = ubah_xlsx(&asli, lembar, sel)?;

    // Salinan file asli, jaga-jaga.
    std::fs::create_dir_all(folder_salinan).map_err(|e| format!("Folder salinan tidak bisa dibuat: {e}"))?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let waktu = chrono::Local::now().format("%Y-%m-%d %H.%M.%S");
    let mut salinan = folder_salinan.join(format!("{stem} (sebelum diubah {waktu}).xlsx"));
    let mut n = 2;
    while salinan.exists() {
        salinan = folder_salinan.join(format!("{stem} (sebelum diubah {waktu}) {n}.xlsx"));
        n += 1;
    }
    std::fs::write(&salinan, &asli).map_err(|e| format!("Salinan file asli gagal dibuat: {e}"))?;

    // Tulis ke file sementara di folder yang sama, lalu ganti.
    let sementara = path.with_extension("xlsx.menyimpan");
    std::fs::write(&sementara, baru).map_err(|e| format!("File Excel gagal disimpan: {e}"))?;
    std::fs::rename(&sementara, path).map_err(|e| {
        let _ = std::fs::remove_file(&sementara);
        format!("File Excel gagal disimpan: {e}")
    })?;
    Ok(salinan)
}

/// Ubah isi file xlsx di memori.
pub fn ubah_xlsx(asli: &[u8], lembar: &str, sel: &[Sel]) -> Result<Vec<u8>, String> {
    let mut z = ZipArchive::new(Cursor::new(asli)).map_err(|_| "File ini bukan file Excel (.xlsx) yang sah.".to_string())?;
    let jalur = jalur_sheet(&mut z, lembar)?;
    let mut xml = String::new();
    z.by_name(&jalur)
        .map_err(|_| format!("Sheet \"{lembar}\" tidak ditemukan di file."))?
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    let xml_baru = ubah_sheet(&xml, sel)?;
    roxmltree::Document::parse(&xml_baru).map_err(|e| format!("Gagal menyusun isi sheet: {e}"))?;

    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let nama = z.by_index_raw(i).map_err(|e| e.to_string())?.name().map_err(|e| e.to_string())?.to_string();
        if nama == jalur {
            let o = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            w.start_file(nama, o).map_err(|e| e.to_string())?;
            w.write_all(xml_baru.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            let f = z.by_index_raw(i).map_err(|e| e.to_string())?;
            w.raw_copy_file(f).map_err(|e| e.to_string())?;
        }
    }
    Ok(w.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Cari lokasi file XML sheet bernama `lembar`, mis. "xl/worksheets/sheet1.xml".
fn jalur_sheet<R: Read + std::io::Seek>(z: &mut ZipArchive<R>, lembar: &str) -> Result<String, String> {
    let baca = |z: &mut ZipArchive<R>, n: &str| -> Result<String, String> {
        let mut s = String::new();
        z.by_name(n).map_err(|_| format!("Bagian {n} tidak ada di file."))?.read_to_string(&mut s).map_err(|e| e.to_string())?;
        Ok(s)
    };
    let wb = baca(z, "xl/workbook.xml")?;
    let rels = baca(z, "xl/_rels/workbook.xml.rels")?;
    let wb = roxmltree::Document::parse(&wb).map_err(|e| e.to_string())?;
    let rels = roxmltree::Document::parse(&rels).map_err(|e| e.to_string())?;
    let rid = wb
        .descendants()
        .find(|n| n.has_tag_name("sheet") && n.attribute("name") == Some(lembar))
        .and_then(|n| n.attributes().find(|a| a.name() == "id").map(|a| a.value().to_string()))
        .ok_or_else(|| format!("Sheet \"{lembar}\" tidak ditemukan di file."))?;
    let target = rels
        .descendants()
        .find(|n| n.has_tag_name("Relationship") && n.attribute("Id") == Some(rid.as_str()))
        .and_then(|n| n.attribute("Target"))
        .ok_or("Letak sheet tidak ditemukan di file.")?;
    Ok(match target.strip_prefix('/') {
        Some(t) => t.to_string(),
        None => format!("xl/{target}"),
    })
}

/// "A" = 0, "Z" = 25, "AA" = 26.
fn huruf_kolom(mut k: u32) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (k % 26) as u8);
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

fn kolom_dari_ref(r: &str) -> Option<u32> {
    let huruf: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if huruf.is_empty() {
        return None;
    }
    Some(huruf.bytes().fold(0u32, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A' + 1) as u32) - 1)
}

fn atribut<'a>(tag: &'a str, nama: &str) -> Option<&'a str> {
    let pola = format!(" {nama}=\"");
    let i = tag.find(&pola)? + pola.len();
    let j = tag[i..].find('"')? + i;
    Some(&tag[i..j])
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Angka biasa yang aman disimpan sebagai angka (bukan NIK/NISN panjang atau berawalan 0).
fn angka_biasa(v: &str) -> bool {
    let t = v.strip_prefix('-').unwrap_or(v);
    let (bulat, pecahan) = t.split_once(['.', ',']).unwrap_or((t, ""));
    !bulat.is_empty()
        && bulat.len() <= 12
        && bulat.chars().all(|c| c.is_ascii_digit())
        && pecahan.chars().all(|c| c.is_ascii_digit())
        && !(bulat.len() > 1 && bulat.starts_with('0'))
        && !(t.contains(['.', ',']) && pecahan.is_empty())
}

/// Susun sel baru dengan gaya (s) sel lama.
fn sel_baru(ref_: &str, tag_lama: Option<&str>, nilai: &str) -> String {
    let gaya = tag_lama.and_then(|t| atribut(t, "s")).map(|s| format!(" s=\"{s}\"")).unwrap_or_default();
    let jenis_lama = tag_lama.and_then(|t| atribut(t, "t")).unwrap_or("n");
    let v = nilai.trim();
    if v.is_empty() {
        format!("<c r=\"{ref_}\"{gaya}/>")
    } else if jenis_lama == "n" && angka_biasa(v) {
        format!("<c r=\"{ref_}\"{gaya}><v>{}</v></c>", v.replace(',', "."))
    } else {
        format!("<c r=\"{ref_}\"{gaya} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(v))
    }
}

/// (posisi awal, posisi akhir) setiap elemen `<tag ...>...</tag>` atau `<tag .../>` di `xml[dari..sampai]`.
fn cari_elemen(xml: &str, tag: &str, dari: usize, sampai: usize) -> Result<Vec<(usize, usize)>, String> {
    let buka = format!("<{tag}");
    let tutup = format!("</{tag}>");
    let mut hasil = Vec::new();
    let mut i = dari;
    while let Some(p) = xml[i..sampai].find(&buka) {
        let a = i + p;
        let sesudah = xml.as_bytes().get(a + buka.len()).copied();
        if !matches!(sesudah, Some(b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r')) {
            i = a + buka.len();
            continue;
        }
        let akhir_tag = xml[a..sampai].find('>').ok_or("Isi sheet tidak lengkap.")? + a;
        let b = if xml.as_bytes()[akhir_tag - 1] == b'/' {
            akhir_tag + 1
        } else {
            xml[akhir_tag..sampai].find(&tutup).ok_or("Isi sheet tidak lengkap.")? + akhir_tag + tutup.len()
        };
        hasil.push((a, b));
        i = b;
    }
    Ok(hasil)
}

fn ubah_sheet(xml: &str, sel: &[Sel]) -> Result<String, String> {
    let awal = xml.find("<sheetData").ok_or("Sheet tidak berisi data.")?;
    let akhir = xml.find("</sheetData>").ok_or("Sheet tidak berisi data.")?;
    let mut per_baris: BTreeMap<u32, BTreeMap<u32, &str>> = BTreeMap::new();
    for s in sel {
        per_baris.entry(s.baris + 1).or_default().insert(s.kolom, &s.nilai);
    }
    let baris = cari_elemen(xml, "row", awal, akhir)?;
    // (awal, akhir, isi pengganti), lalu diganti dari belakang agar posisi tetap.
    let mut ganti: Vec<(usize, usize, String)> = Vec::new();
    for (no, ubah) in &per_baris {
        let &(a, b) = baris
            .iter()
            .find(|(a, _)| {
                let tag_akhir = xml[*a..].find('>').map(|j| *a + j).unwrap_or(*a);
                atribut(&xml[*a..tag_akhir], "r").and_then(|r| r.parse::<u32>().ok()) == Some(*no)
            })
            .ok_or_else(|| format!("Baris {no} tidak ditemukan di sheet."))?;
        let row = &xml[a..b];
        let tag_akhir = row.find('>').unwrap();
        let tutup_sendiri = row.as_bytes()[tag_akhir - 1] == b'/';
        let kepala = if tutup_sendiri { format!("{}>", &row[..tag_akhir - 1]) } else { row[..=tag_akhir].to_string() };
        let isi = if tutup_sendiri { "" } else { &row[tag_akhir + 1..row.len() - "</row>".len()] };

        // Sel yang ada: (kolom, teks sel).
        let mut sel_ada: Vec<(u32, String)> = Vec::new();
        for (ca, cb) in cari_elemen(isi, "c", 0, isi.len())? {
            let teks = &isi[ca..cb];
            let tag = &teks[..teks.find('>').unwrap()];
            let k = atribut(tag, "r").and_then(kolom_dari_ref).ok_or("Ada sel tanpa alamat di sheet; file ini belum bisa diubah.")?;
            sel_ada.push((k, teks.to_string()));
        }
        for (&k, nilai) in ubah {
            let ref_ = format!("{}{no}", huruf_kolom(k));
            match sel_ada.iter_mut().find(|(x, _)| *x == k) {
                Some((_, teks)) => {
                    let tag = teks[..teks.find('>').unwrap()].to_string();
                    *teks = sel_baru(&ref_, Some(&tag), nilai);
                }
                None => {
                    let pos = sel_ada.iter().position(|(x, _)| *x > k).unwrap_or(sel_ada.len());
                    sel_ada.insert(pos, (k, sel_baru(&ref_, None, nilai)));
                }
            }
        }
        // Teks di antara sel (jarang ada) dibuang; isi sel disusun ulang berurutan.
        let isi_baru: String = sel_ada.into_iter().map(|(_, t)| t).collect();
        ganti.push((a, b, format!("{kepala}{isi_baru}</row>")));
    }
    let mut hasil = xml.to_string();
    ganti.sort_by(|x, y| y.0.cmp(&x.0));
    for (a, b, t) in ganti {
        hasil.replace_range(a..b, &t);
    }
    Ok(hasil)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn alamat_kolom() {
        assert_eq!(huruf_kolom(0), "A");
        assert_eq!(huruf_kolom(25), "Z");
        assert_eq!(huruf_kolom(26), "AA");
        assert_eq!(huruf_kolom(65), "BN");
        for k in [0, 25, 26, 65, 700] {
            assert_eq!(kolom_dari_ref(&format!("{}12", huruf_kolom(k))), Some(k));
        }
        assert!(angka_biasa("15") && angka_biasa("12,5") && !angka_biasa("1234567890123456") && !angka_biasa("0812"));
    }

    #[test]
    fn ubah_sel_sheet() {
        let xml = r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row><row r="2" spans="1:4"><c r="A2" s="3" t="s"><v>1</v></c><c r="C2"><v>7</v></c></row><row r="3"/></sheetData></worksheet>"#;
        let hasil = ubah_sheet(
            xml,
            &[
                Sel { baris: 1, kolom: 0, nilai: "Budi & Ani".into() },
                Sel { baris: 1, kolom: 1, nilai: "baru".into() },
                Sel { baris: 1, kolom: 2, nilai: "15".into() },
                Sel { baris: 2, kolom: 3, nilai: "".into() },
            ],
        )
        .unwrap();
        roxmltree::Document::parse(&hasil).unwrap();
        assert!(hasil.contains(r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>"#), "baris lain tidak berubah");
        assert!(hasil.contains(r#"<c r="A2" s="3" t="inlineStr"><is><t xml:space="preserve">Budi &amp; Ani</t></is></c><c r="B2" t="inlineStr">"#));
        assert!(hasil.contains(r#"<c r="C2"><v>15</v></c></row>"#));
        assert!(hasil.contains(r#"<row r="3"><c r="D3"/></row>"#));
    }
}
