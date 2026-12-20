//! Mengisi template .docx: mengganti `{{kode}}` dengan nilai, lalu
//! menggabungkan banyak siswa ke satu dokumen (tiap siswa mulai di halaman baru).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub fn xml_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            _ => o.push(c),
        }
    }
    o
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Satu elemen `<w:t>` di dalam XML.
struct TeksRun {
    /// Posisi tag pembuka `<w:t ...>` (awal & akhir, byte).
    tag_awal: usize,
    tag_akhir: usize,
    /// Posisi akhir isi (byte) di XML.
    isi_akhir: usize,
    teks: String,
}

fn cari_teks_run(xml: &str) -> Vec<TeksRun> {
    let mut hasil = Vec::new();
    let b = xml.as_bytes();
    let mut i = 0;
    while let Some(off) = xml[i..].find("<w:t") {
        let mulai = i + off;
        let setelah = mulai + 4;
        let c = b.get(setelah).copied().unwrap_or(0);
        if c != b'>' && c != b' ' {
            i = setelah;
            continue;
        }
        let Some(tutup_tag) = xml[setelah..].find('>') else { break };
        let tag_akhir = setelah + tutup_tag + 1;
        if b[tag_akhir - 2] == b'/' {
            // <w:t/> kosong
            i = tag_akhir;
            continue;
        }
        let Some(off_tutup) = xml[tag_akhir..].find("</w:t>") else { break };
        let isi_akhir = tag_akhir + off_tutup;
        hasil.push(TeksRun {
            tag_awal: mulai,
            tag_akhir,
            isi_akhir,
            teks: xml_unescape(&xml[tag_akhir..isi_akhir]),
        });
        i = isi_akhir + 6;
    }
    hasil
}

/// Cari semua `{{kode}}` di teks gabungan. Mengembalikan (awal, akhir, kode) dalam byte.
fn cari_kode(teks: &str) -> Vec<(usize, usize, String)> {
    let mut hasil = Vec::new();
    let mut i = 0;
    while let Some(a) = teks[i..].find("{{") {
        let awal = i + a;
        let Some(z) = teks[awal + 2..].find("}}") else { break };
        let akhir = awal + 2 + z + 2;
        let kode = teks[awal + 2..akhir - 2].trim().to_lowercase();
        let valid = !kode.is_empty()
            && kode.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            hasil.push((awal, akhir, kode));
            i = akhir;
        } else {
            i = awal + 2;
        }
    }
    hasil
}

/// Ganti semua `{{kode}}` di XML Word. Word sering memecah satu kode menjadi
/// beberapa `<w:t>`; nilai ditaruh di `<w:t>` tempat kode dimulai dan sisa
/// potongannya dihapus. Kode yang tidak dikenal dibiarkan apa adanya dan dicatat.
pub fn isi_xml(xml: &str, nilai: &BTreeMap<String, String>, tak_dikenal: &mut BTreeSet<String>) -> String {
    let runs = cari_teks_run(xml);
    if runs.is_empty() {
        return xml.to_string();
    }
    // Teks gabungan dan posisi awal tiap run di dalamnya.
    let mut gabungan = String::new();
    let mut awal_run = Vec::with_capacity(runs.len());
    for r in &runs {
        awal_run.push(gabungan.len());
        gabungan.push_str(&r.teks);
    }
    let kode: Vec<_> = cari_kode(&gabungan)
        .into_iter()
        .filter(|(_, _, k)| {
            if nilai.contains_key(k) {
                true
            } else {
                tak_dikenal.insert(k.clone());
                false
            }
        })
        .collect();
    if kode.is_empty() {
        return xml.to_string();
    }

    // Teks baru per run.
    let mut baru: Vec<Option<String>> = vec![None; runs.len()];
    for (idx, r) in runs.iter().enumerate() {
        let a = awal_run[idx];
        let z = a + r.teks.len();
        let kena = kode.iter().any(|(ka, kz, _)| *ka < z && *kz > a);
        if !kena {
            continue;
        }
        let mut t = String::new();
        let mut pos = a;
        while pos < z {
            if let Some((ka, kz, k)) = kode.iter().find(|(ka, kz, _)| pos >= *ka && pos < *kz) {
                if pos == *ka {
                    t.push_str(&nilai[k]);
                }
                pos = (*kz).min(z);
            } else {
                let ch = gabungan[pos..].chars().next().unwrap();
                t.push(ch);
                pos += ch.len_utf8();
            }
        }
        baru[idx] = Some(t);
    }

    let mut o = String::with_capacity(xml.len() + 1024);
    let mut terakhir = 0;
    for (idx, r) in runs.iter().enumerate() {
        let Some(t) = &baru[idx] else { continue };
        o.push_str(&xml[terakhir..r.tag_awal]);
        let tag = &xml[r.tag_awal..r.tag_akhir];
        if tag.contains("xml:space") {
            o.push_str(tag);
        } else {
            o.push_str("<w:t xml:space=\"preserve\">");
        }
        // Baris baru di dalam isian menjadi ganti baris Word.
        o.push_str(&xml_escape(t).replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">"));
        terakhir = r.isi_akhir;
    }
    o.push_str(&xml[terakhir..]);
    o
}

/// Ukuran pas foto di lembar: 2,94 x 3,92 cm (3:4), dalam EMU (1 twip = 635 EMU).
pub const FOTO_CX: u64 = 1665 * 635;
pub const FOTO_CY: u64 = 2220 * 635;

/// Ganti paragraf yang berisi penanda foto dengan paragraf berisi gambar `rid`.
pub fn pasang_foto(xml: &str, rid: &str, no: u32) -> String {
    let penanda = crate::isian::PENANDA_FOTO;
    let mut o = xml.to_string();
    while let Some(pos) = o.find(penanda) {
        let awal = [o[..pos].rfind("<w:p>"), o[..pos].rfind("<w:p ")].into_iter().flatten().max();
        let akhir = o[pos..].find("</w:p>").map(|z| pos + z + "</w:p>".len());
        let (Some(a), Some(z)) = (awal, akhir) else {
            o = o.replacen(penanda, "", 1);
            continue;
        };
        let (cx, cy) = (FOTO_CX, FOTO_CY);
        let gambar = format!(
            "<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:drawing>\
<wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
<wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{no}\" name=\"Foto {no}\"/>\
<a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{no}\" name=\"foto{no}.jpg\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"{rid}\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
</a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        );
        o.replace_range(a..z, &gambar);
    }
    o
}

/// Sisipkan pemisah halaman di awal paragraf pertama supaya siswa berikutnya
/// mulai di halaman baru. Memakai `<w:br w:type="page"/>` karena dikenali oleh
/// Word, WPS, maupun LibreOffice. Jika isi diawali tabel, pakai paragraf pemisah.
const PINDAH_HALAMAN: &str = "<w:r><w:br w:type=\"page\"/></w:r>";

fn mulai_halaman_baru(isi: &str) -> String {
    let t = isi.trim_start();
    if t.starts_with("<w:p>") || t.starts_with("<w:p ") {
        let tutup = t.find('>').unwrap() + 1;
        let sisa = &t[tutup..];
        let setelah_ppr = if sisa.starts_with("<w:pPr/>") {
            Some(8)
        } else if sisa.starts_with("<w:pPr>") {
            sisa.find("</w:pPr>").map(|z| z + 8)
        } else {
            Some(0)
        };
        if let Some(z) = setelah_ppr {
            return format!("{}{}{PINDAH_HALAMAN}{}", &t[..tutup], &sisa[..z], &sisa[z..]);
        }
    }
    format!("<w:p>{PINDAH_HALAMAN}</w:p>{t}")
}

pub struct HasilDokumen {
    pub bytes: Vec<u8>,
    pub kode_tak_dikenal: BTreeSet<String>,
}

/// Buat satu dokumen .docx berisi semua siswa dalam `daftar`.
pub fn buat_dokumen(template: &[u8], daftar: &[BTreeMap<String, String>]) -> Result<HasilDokumen, String> {
    let mut arsip = ZipArchive::new(Cursor::new(template))
        .map_err(|e| format!("Template bukan file .docx yang valid: {e}"))?;

    let mut dokumen = String::new();
    arsip
        .by_name("word/document.xml")
        .map_err(|_| "Template tidak berisi word/document.xml".to_string())?
        .read_to_string(&mut dokumen)
        .map_err(|e| e.to_string())?;

    let a = dokumen.find("<w:body>").ok_or("Format template tidak dikenali (<w:body>).")? + "<w:body>".len();
    let z = dokumen.rfind("</w:body>").ok_or("Format template tidak dikenali (</w:body>).")?;
    let kepala = &dokumen[..a];
    let badan = &dokumen[a..z];
    let ekor = &dokumen[z..];
    let (isi, sect) = match badan.rfind("<w:sectPr") {
        Some(p) => (&badan[..p], &badan[p..]),
        None => (badan, ""),
    };

    let mut tak_dikenal = BTreeSet::new();
    let mut gabung = String::with_capacity(isi.len() * daftar.len().max(1));
    // Pas foto: (rId, nama file di dalam docx, isi JPEG)
    let mut foto: Vec<(String, String, Vec<u8>)> = Vec::new();
    for (i, nilai) in daftar.iter().enumerate() {
        let mut terisi = isi_xml(isi, nilai, &mut tak_dikenal);
        if terisi.contains(crate::isian::PENANDA_FOTO) {
            match nilai.get(crate::isian::BERKAS_FOTO).and_then(|b| std::fs::read(b).ok()) {
                Some(jpg) => {
                    let rid = format!("rIdFotoBI{i}");
                    terisi = pasang_foto(&terisi, &rid, 90_000 + i as u32);
                    foto.push((rid, format!("media/fotobi{i}.jpg"), jpg));
                }
                None => terisi = terisi.replace(crate::isian::PENANDA_FOTO, ""),
            }
        }
        if i == 0 {
            gabung.push_str(&terisi);
        } else {
            gabung.push_str(&mulai_halaman_baru(&terisi));
        }
    }
    let dokumen_baru = format!("{kepala}{gabung}{sect}{ekor}");

    // Tulis ulang zip: semua file disalin, document.xml diganti.
    let mut keluar = ZipWriter::new(Cursor::new(Vec::new()));
    let opsi = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for i in 0..arsip.len() {
        let mut f = arsip.by_index(i).map_err(|e| e.to_string())?;
        let nama = f.name().map_err(|e| e.to_string())?.to_string();
        if f.is_dir() {
            continue;
        }
        keluar.start_file(nama.as_str(), opsi).map_err(|e| e.to_string())?;
        if nama == "word/document.xml" {
            keluar.write_all(dokumen_baru.as_bytes()).map_err(|e| e.to_string())?;
        } else if nama == "word/_rels/document.xml.rels" && !foto.is_empty() {
            let mut rels = String::new();
            f.read_to_string(&mut rels).map_err(|e| e.to_string())?;
            let tambahan: String = foto
                .iter()
                .map(|(rid, target, _)| {
                    format!("<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{target}\"/>")
                })
                .collect();
            let rels = match rels.rfind("</Relationships>") {
                Some(z) => format!("{}{tambahan}{}", &rels[..z], &rels[z..]),
                None => rels,
            };
            keluar.write_all(rels.as_bytes()).map_err(|e| e.to_string())?;
        } else if nama == "[Content_Types].xml" && !foto.is_empty() {
            let mut ct = String::new();
            f.read_to_string(&mut ct).map_err(|e| e.to_string())?;
            if !ct.to_ascii_lowercase().contains("extension=\"jpg\"") {
                if let Some(z) = ct.find("<Default ") {
                    ct.insert_str(z, "<Default Extension=\"jpg\" ContentType=\"image/jpeg\"/>");
                }
            }
            keluar.write_all(ct.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            keluar.write_all(&buf).map_err(|e| e.to_string())?;
        }
    }
    for (_, target, jpg) in &foto {
        keluar.start_file(format!("word/{target}"), opsi).map_err(|e| e.to_string())?;
        keluar.write_all(jpg).map_err(|e| e.to_string())?;
    }
    let bytes = keluar.finish().map_err(|e| e.to_string())?.into_inner();
    Ok(HasilDokumen { bytes, kode_tak_dikenal: tak_dikenal })
}

/// Daftar kode `{{...}}` yang dipakai di sebuah template.
pub fn kode_di_template(template: &[u8]) -> Result<BTreeSet<String>, String> {
    let mut arsip = ZipArchive::new(Cursor::new(template)).map_err(|e| e.to_string())?;
    let mut dokumen = String::new();
    arsip
        .by_name("word/document.xml")
        .map_err(|e| e.to_string())?
        .read_to_string(&mut dokumen)
        .map_err(|e| e.to_string())?;
    let teks: String = cari_teks_run(&dokumen).into_iter().map(|r| r.teks).collect();
    Ok(cari_kode(&teks).into_iter().map(|(_, _, k)| k).collect())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn kode_terpecah() {
        let xml = r#"<w:p><w:r><w:t>Nama: {{na</w:t></w:r><w:r><w:t>ma}} ok</w:t></w:r><w:r><w:t xml:space="preserve"> {{x}}</w:t></w:r></w:p>"#;
        let mut m = BTreeMap::new();
        m.insert("nama".to_string(), "BUDI & ANI".to_string());
        let mut td = BTreeSet::new();
        let o = isi_xml(xml, &m, &mut td);
        assert!(o.contains("Nama: BUDI &amp; ANI</w:t>"), "{o}");
        assert!(o.contains("<w:t xml:space=\"preserve\"> ok</w:t>"), "{o}");
        assert!(o.contains("{{x}}"));
        assert!(td.contains("x"));
    }

    #[test]
    fn halaman_baru() {
        let p = r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>X</w:t></w:r></w:p>"#;
        assert_eq!(
            mulai_halaman_baru(p),
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:br w:type="page"/></w:r><w:r><w:t>X</w:t></w:r></w:p>"#
        );
        assert!(mulai_halaman_baru("<w:p><w:r/></w:p>").starts_with("<w:p><w:r><w:br"));
        assert!(mulai_halaman_baru("<w:tbl></w:tbl>").starts_with("<w:p><w:r><w:br"));
    }
}
