//! Template bawaan "Lembar Buku Induk Anak Didik TK" (2 halaman per anak),
//! dibuat langsung sebagai .docx berisi kode `{{...}}`.
//! Pengguna bisa menyimpannya, mengubahnya di Word, lalu memakainya sebagai template sendiri.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::docx::xml_escape;
use crate::isian::Kertas;

// Ukuran dalam twip (1 cm = 567 twip).
const KIRI: u32 = 1701;
const KANAN: u32 = 1134;
const ATAS: u32 = 1134;
const BAWAH: u32 = 1134;

struct Halaman {
    lebar: u32,
    tinggi: u32,
}

fn halaman(k: Kertas) -> Halaman {
    match k {
        Kertas::A4 => Halaman { lebar: 11906, tinggi: 16838 },
        Kertas::F4 => Halaman { lebar: 12242, tinggi: 18709 },
    }
}

fn run(teks: &str, tebal: bool, ukuran: Option<u32>) -> String {
    let mut rpr = String::new();
    if tebal {
        rpr.push_str("<w:b/>");
    }
    if let Some(u) = ukuran {
        rpr.push_str(&format!("<w:sz w:val=\"{u}\"/><w:szCs w:val=\"{u}\"/>"));
    }
    let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
    format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_escape(teks))
}

fn run_garis_bawah(teks: &str, ukuran: u32) -> String {
    format!(
        "<w:r><w:rPr><w:b/><w:u w:val=\"single\"/><w:sz w:val=\"{ukuran}\"/><w:szCs w:val=\"{ukuran}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
        xml_escape(teks)
    )
}

fn paragraf(isi: &str, ppr: &str) -> String {
    format!("<w:p><w:pPr>{ppr}</w:pPr>{isi}</w:p>")
}

fn judul(teks: &str, halaman_baru: bool) -> String {
    let pb = if halaman_baru { "<w:r><w:br w:type=\"page\"/></w:r>" } else { "" };
    let sebelum = if halaman_baru { 0 } else { 200 };
    paragraf(
        &format!("{pb}{}", run(teks, true, None)),
        &format!("<w:keepNext/><w:spacing w:before=\"{sebelum}\" w:after=\"80\"/>"),
    )
}

fn kosong(tinggi: u32) -> String {
    paragraf("", &format!("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{tinggi}\" w:lineRule=\"exact\"/>"))
}

fn sel(lebar: u32, isi: &str, tebal: bool) -> String {
    format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"{lebar}\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        paragraf(&run(isi, tebal, None), "<w:spacing w:before=\"10\" w:after=\"10\"/>")
    )
}

/// Baris isian: (nomor, label, nilai). Nilai kosong + label tebal = sub-judul.
enum Baris<'a> {
    Isi(&'a str, &'a str, &'a str),
    Sub(&'a str, &'a str),
}

fn tabel_isian(lebar_total: u32, baris: &[Baris]) -> String {
    let no = 567;
    let label = 4100;
    let titik2 = 284;
    let nilai = lebar_total - no - label - titik2;
    let mut s = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"{lebar_total}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/>\
<w:tblCellMar><w:left w:w=\"40\" w:type=\"dxa\"/><w:right w:w=\"40\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"{no}\"/><w:gridCol w:w=\"{label}\"/><w:gridCol w:w=\"{titik2}\"/><w:gridCol w:w=\"{nilai}\"/></w:tblGrid>"
    );
    for b in baris {
        s.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
        match b {
            Baris::Isi(n, l, v) => {
                s.push_str(&sel(no, n, false));
                s.push_str(&sel(label, l, false));
                s.push_str(&sel(titik2, ":", false));
                s.push_str(&sel(nilai, v, false));
            }
            Baris::Sub(n, l) => {
                s.push_str(&sel(no, n, true));
                s.push_str(&sel(label, l, true));
                s.push_str(&sel(titik2, "", false));
                s.push_str(&sel(nilai, "", false));
            }
        }
        s.push_str("</w:tr>");
    }
    s.push_str("</w:tbl>");
    s
}

const GARIS_SEL: &str = "<w:top w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>\
<w:left w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>\
<w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>\
<w:right w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>";

/// Sel kepala lembar. `kotak` = diberi garis tepi; `gabung` = vMerge ("restart"/"continue").
fn sel_kepala(lebar: u32, rentang: u32, isi: &str, tebal: bool, kotak: bool, gabung: Option<&str>) -> String {
    let mut tcpr = format!("<w:tcW w:w=\"{lebar}\" w:type=\"dxa\"/>");
    if rentang > 1 {
        tcpr.push_str(&format!("<w:gridSpan w:val=\"{rentang}\"/>"));
    }
    if let Some(g) = gabung {
        tcpr.push_str(&format!("<w:vMerge w:val=\"{g}\"/>"));
    }
    if kotak {
        tcpr.push_str(&format!("<w:tcBorders>{GARIS_SEL}</w:tcBorders>"));
    }
    tcpr.push_str("<w:vAlign w:val=\"center\"/>");
    let jc = if kotak { "<w:jc w:val=\"center\"/>" } else { "" };
    format!("<w:tc><w:tcPr>{tcpr}</w:tcPr>{}</w:tc>", paragraf(&run(isi, tebal, None), jc))
}

/// Kepala lembar seperti formulir sekolah: kotak No. Induk, No. Urut, Kelompok, dan
/// Tahun Pelajaran di kiri, kotak pas foto 3 x 4 di kanan atas.
fn tabel_kepala(lebar_total: u32) -> String {
    let (label, kotak_a, kotak_b, jarak1, label_urut, kotak_urut, foto) = (2050, 1100, 1100, 350, 1050, 1350, 1701);
    let jarak2 = lebar_total.saturating_sub(label + kotak_a + kotak_b + jarak1 + label_urut + kotak_urut + foto).max(200);
    let kiri = label + kotak_a + kotak_b + jarak1 + label_urut + kotak_urut + jarak2;
    let kosong_kanan = jarak1 + label_urut + kotak_urut + jarak2;
    let baris = |tinggi: u32, isi: String| {
        format!("<w:tr><w:trPr><w:trHeight w:val=\"{tinggi}\" w:hRule=\"exact\"/><w:cantSplit/></w:trPr>{isi}</w:tr>")
    };
    let foto_lanjut = sel_kepala(foto, 1, "", false, true, Some("continue"));
    let foto_awal = format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"{foto}\" w:type=\"dxa\"/><w:vMerge w:val=\"restart\"/><w:tcBorders>{GARIS_SEL}</w:tcBorders>\
<w:tcMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"0\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tcMar>\
</w:tcPr>{}</w:tc>",
        // {{foto}} diganti pas foto anak; jika belum ada foto, tertulis "Photo / 3 x 4".
        paragraf(&run("{{foto}}", true, None), "<w:jc w:val=\"center\"/><w:spacing w:before=\"820\" w:after=\"0\"/>"),
    );
    let mut s = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/>\
<w:tblCellMar><w:left w:w=\"60\" w:type=\"dxa\"/><w:right w:w=\"60\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"{label}\"/><w:gridCol w:w=\"{kotak_a}\"/><w:gridCol w:w=\"{kotak_b}\"/><w:gridCol w:w=\"{jarak1}\"/>\
<w:gridCol w:w=\"{label_urut}\"/><w:gridCol w:w=\"{kotak_urut}\"/><w:gridCol w:w=\"{jarak2}\"/><w:gridCol w:w=\"{foto}\"/></w:tblGrid>",
        kiri + foto
    );
    // No. Induk [kotak]   No. Urut [kotak]   [foto]
    s.push_str(&baris(
        440,
        [
            sel_kepala(label, 1, "No. Induk", true, false, None),
            sel_kepala(kotak_a + kotak_b, 2, "{{no_induk}}", false, true, None),
            sel_kepala(jarak1, 1, "", false, false, None),
            sel_kepala(label_urut, 1, "No. Urut", true, false, None),
            sel_kepala(kotak_urut, 1, "{{no_urut}}", false, true, None),
            sel_kepala(jarak2, 1, "", false, false, None),
            foto_awal,
        ]
        .concat(),
    ));
    s.push_str(&baris(220, [sel_kepala(kiri, 7, "", false, false, None), foto_lanjut.clone()].concat()));
    for (judul, a, b) in [("Kelompok", "{{rombel}}", ""), ("Tahun Pelajaran", "{{tahun_awal}}", "{{tahun_akhir}}")] {
        s.push_str(&baris(
            420,
            [
                sel_kepala(label, 1, judul, true, false, None),
                sel_kepala(kotak_a, 1, a, false, true, None),
                sel_kepala(kotak_b, 1, b, false, true, None),
                sel_kepala(kosong_kanan, 4, "", false, false, None),
                foto_lanjut.clone(),
            ]
            .concat(),
        ));
    }
    // Sisa tinggi kotak foto (4 cm = 2268 twip).
    s.push_str(&baris(2268 - 440 - 220 - 840, [sel_kepala(kiri, 7, "", false, false, None), foto_lanjut].concat()));
    s.push_str("</w:tbl>");
    s
}

fn isi_dokumen(kertas: Kertas) -> String {
    let h = halaman(kertas);
    let lebar = h.lebar - KIRI - KANAN;
    use Baris::*;

    let mut b = String::new();
    // ---------------- Halaman 1 ----------------
    b.push_str(&paragraf(
        &run_garis_bawah("LEMBAR BUKU INDUK ANAK DIDIK TK", 28),
        "<w:jc w:val=\"center\"/><w:spacing w:after=\"0\"/>",
    ));
    b.push_str(&paragraf(
        &run("{{nama_sekolah}}", true, Some(24)),
        "<w:jc w:val=\"center\"/><w:spacing w:after=\"360\"/>",
    ));
    b.push_str(&tabel_kepala(lebar));
    b.push_str(&kosong(240));
    b.push_str(&judul("A.  IDENTITAS ANAK DIDIK", false));
    b.push_str(&tabel_isian(
        lebar,
        &[
            Sub("1.", "Nama Anak Didik"),
            Isi("", "a. Nama Lengkap", "{{nama}}"),
            Isi("", "b. Nama Panggilan", "{{nama_panggilan}}"),
            Isi("2.", "Jenis Kelamin", "{{jenis_kelamin}}"),
            Isi("3.", "Tempat dan Tanggal Lahir", "{{ttl}}"),
            Sub("4.", "Alamat Rumah"),
            Isi("", "a. Jalan", "{{alamat_jalan}}"),
            Isi("", "b. RT / RW / Dusun", "{{alamat_rt_rw}}"),
            Isi("", "c. Desa / Kelurahan", "{{desa}}"),
            Isi("", "d. Kecamatan", "{{kecamatan}}"),
            Isi("", "e. Kabupaten", "{{kabupaten}}"),
            Isi("", "f. Provinsi", "{{provinsi}}"),
            Isi("", "g. Kode Pos", "{{kode_pos}}"),
            Isi("5.", "Agama", "{{agama}}"),
            Isi("6.", "Kewarganegaraan", "{{kewarganegaraan}}"),
            Isi("7.", "Anak Keberapa", "{{anak_ke}}"),
            Isi("8.", "Jumlah Saudara Kandung", "{{saudara_kandung}}"),
            Isi("9.", "Jumlah Saudara Tiri", "{{saudara_tiri}}"),
            Isi("10.", "Jumlah Saudara Angkat", "{{saudara_angkat}}"),
            Isi("11.", "Anak Yatim / Piatu / Yatim Piatu *)", "{{yatim_piatu}}"),
            Isi("12.", "Bahasa Sehari-hari di Rumah", "{{bahasa}}"),
            Isi("13.", "Golongan Darah", "{{gol_darah}}"),
            Isi("14.", "Penyakit yang Pernah Diderita", "{{penyakit}}"),
            Isi("15.", "Imunisasi yang Pernah Diterima", "{{imunisasi}}"),
            Isi("16.", "Ciri-ciri Khusus", "{{ciri_khusus}}"),
            Isi("17.", "No. HP", "{{hp}}"),
        ],
    ));

    // ---------------- Halaman 2 ----------------
    b.push_str(&judul("B.  IDENTITAS ORANG TUA / WALI", true));
    b.push_str(&tabel_isian(
        lebar,
        &[
            Sub("1.", "Ayah"),
            Isi("", "a. Nama", "{{ayah_nama}}"),
            Isi("", "b. Tempat dan Tanggal Lahir", "{{ayah_ttl}}"),
            Isi("", "c. Agama", "{{ayah_agama}}"),
            Isi("", "d. Kewarganegaraan", "{{ayah_kewarganegaraan}}"),
            Isi("", "e. Pendidikan", "{{ayah_pendidikan}}"),
            Isi("", "f. Pekerjaan", "{{ayah_pekerjaan}}"),
            Isi("", "g. Alamat Rumah", "{{ayah_alamat}}"),
            Isi("", "h. No. HP", "{{ayah_hp}}"),
            Sub("2.", "Ibu"),
            Isi("", "a. Nama", "{{ibu_nama}}"),
            Isi("", "b. Tempat dan Tanggal Lahir", "{{ibu_ttl}}"),
            Isi("", "c. Agama", "{{ibu_agama}}"),
            Isi("", "d. Kewarganegaraan", "{{ibu_kewarganegaraan}}"),
            Isi("", "e. Pendidikan", "{{ibu_pendidikan}}"),
            Isi("", "f. Pekerjaan", "{{ibu_pekerjaan}}"),
            Isi("", "g. Alamat Rumah", "{{ibu_alamat}}"),
            Isi("", "h. No. HP", "{{ibu_hp}}"),
            Sub("3.", "Wali"),
            Isi("", "a. Nama", "{{wali_nama}}"),
            Isi("", "b. Tempat dan Tanggal Lahir", "{{wali_ttl}}"),
            Isi("", "c. Agama", "{{wali_agama}}"),
            Isi("", "d. Pekerjaan", "{{wali_pekerjaan}}"),
            Isi("", "e. Alamat", "{{wali_alamat}}"),
        ],
    ));
    b.push_str(&judul("C.  MUTASI", false));
    b.push_str(&tabel_isian(
        lebar,
        &[
            Isi("1.", "Diterima Tanggal", "{{tanggal_diterima}}"),
            Isi("2.", "Ditempatkan di Kelompok", "{{kelompok_diterima}}"),
            Isi("3.", "Berasal dari TK", "{{asal_tk}}"),
            Isi("4.", "Meninggalkan TK Tanggal", "{{tanggal_keluar}}"),
            Isi("5.", "Karena Pindah / Melanjutkan *)", "{{alasan_keluar}}"),
            Isi("", "Ke", "{{keluar_ke}}"),
        ],
    ));
    b.push_str(&judul("D.  KETERANGAN LAIN-LAIN", false));
    b.push_str(&tabel_isian(
        lebar,
        &[
            Isi("1.", "Jarak Tempat Tinggal ke TK", "{{jarak}}"),
            Isi("2.", "Pergi ke TK dengan", "{{transportasi}}"),
        ],
    ));
    b.push_str(&paragraf(
        &run("Catatan: *) Coret yang tidak perlu", false, Some(20)),
        "<w:spacing w:before=\"240\" w:after=\"0\"/>",
    ));

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><w:body>{b}\
<w:sectPr><w:pgSz w:w=\"{}\" w:h=\"{}\"/><w:pgMar w:top=\"{ATAS}\" w:right=\"{KANAN}\" w:bottom=\"{BAWAH}\" w:left=\"{KIRI}\" \
w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        h.lebar, h.tinggi
    )
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;

const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

const CORE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Lembar Buku Induk Anak Didik</dc:title><dc:creator>Aplikasi Buku Induk</dc:creator></cp:coreProperties>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsia="Times New Roman" w:cs="Times New Roman"/><w:sz w:val="24"/><w:szCs w:val="24"/><w:lang w:val="id-ID"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#;

/// File .docx template bawaan.
pub fn template_bawaan(kertas: Kertas) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let o = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let dokumen = isi_dokumen(kertas);
    for (nama, isi) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELS),
        ("docProps/core.xml", CORE),
        ("word/_rels/document.xml.rels", DOC_RELS),
        ("word/styles.xml", STYLES),
        ("word/document.xml", dokumen.as_str()),
    ] {
        z.start_file(nama, o).expect("zip");
        z.write_all(isi.as_bytes()).expect("zip");
    }
    z.finish().expect("zip").into_inner()
}
