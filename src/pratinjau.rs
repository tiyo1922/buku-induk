//! Pratinjau cetak: membaca isi Word (word/document.xml yang sudah terisi data
//! satu anak) lalu menggambarnya sebagai halaman kertas di layar.
//!
//! Yang didukung: paragraf (rata kiri/tengah/kanan, jarak, indentasi, tab dan
//! titik-titik pemandu), gaya paragraf & huruf dari styles.xml, penomoran
//! otomatis sederhana, tabel (lebar kolom, gabung sel, garis, warna sel,
//! tinggi baris), gambar (sebagai kotak), dan pindah halaman.
//! Tidak sempurna seperti Word, tetapi cukup untuk melihat isi dan tata letaknya.
//!
//! Semua ukuran internal memakai twip (1/20 poin, 1 cm = 567 twip).

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Arc;

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontFamily, FontId, Galley, Pos2, Rect, Stroke, Vec2};
use roxmltree::Node;

pub const FONT_SERIF: &str = "serif";
pub const FONT_SERIF_TEBAL: &str = "serif-tebal";
pub const FONT_SERIF_MIRING: &str = "serif-miring";
pub const FONT_SERIF_TEBAL_MIRING: &str = "serif-tebal-miring";

// ---------------------------------------------------------------------------
// Model dokumen
// ---------------------------------------------------------------------------

pub struct Dokumen {
    pub lebar: f32,
    pub tinggi: f32,
    atas: f32,
    bawah: f32,
    kiri: f32,
    kanan: f32,
    blok: Vec<Blok>,
}

enum Blok {
    Paragraf(Paragraf),
    Tabel(Tabel),
    Halaman,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rata {
    Kiri,
    Tengah,
    Kanan,
    Penuh,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum AturanBaris {
    Otomatis,
    Pasti,
    Minimal,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum JenisTab {
    Kiri,
    Tengah,
    Kanan,
    Hapus,
}

#[derive(Clone, Copy, Debug)]
struct Tab {
    pos: f32,
    jenis: JenisTab,
    titik: bool,
}

#[derive(Clone, PartialEq, Debug)]
struct Huruf {
    tebal: bool,
    miring: bool,
    garis_bawah: bool,
    coret: bool,
    kapital: bool,
    sembunyi: bool,
    /// Ukuran dalam poin.
    ukuran: f32,
    warna: Color32,
}

enum Potong {
    Teks(String, Huruf),
    Tab,
    Baris,
    /// Lebar, tinggi, dan file foto (jika ini pas foto anak).
    Gambar(f32, f32, Option<std::path::PathBuf>),
    Halaman,
}

struct Paragraf {
    rata: Rata,
    sebelum: f32,
    sesudah: f32,
    baris: (f32, AturanBaris),
    kiri: f32,
    kanan: f32,
    pertama: f32,
    tab: Vec<Tab>,
    tanda: Huruf,
    potong: Vec<Potong>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Garis {
    tebal: f32,
    warna: Color32,
}

/// Garis tepi: atas, kiri, bawah, kanan, dalam-mendatar, dalam-tegak.
/// `None` = tidak diatur di sini (ikut aturan di atasnya); tebal 0 = tanpa garis.
#[derive(Clone, Copy, Default, Debug)]
struct Batas([Option<Garis>; 6]);

const ATAS: usize = 0;
const KIRI: usize = 1;
const BAWAH: usize = 2;
const KANAN: usize = 3;
const DALAM_H: usize = 4;
const DALAM_V: usize = 5;

impl Batas {
    fn timpa(&mut self, o: &Batas) {
        for i in 0..6 {
            if o.0[i].is_some() {
                self.0[i] = o.0[i];
            }
        }
    }
}

/// Jarak isi sel: atas, kiri, bawah, kanan.
#[derive(Clone, Copy, Default, Debug)]
struct Jarak([Option<f32>; 4]);

impl Jarak {
    fn timpa(&mut self, o: &Jarak) {
        for i in 0..4 {
            if o.0[i].is_some() {
                self.0[i] = o.0[i];
            }
        }
    }
    fn nilai(&self, i: usize, bawaan: f32) -> f32 {
        self.0[i].unwrap_or(bawaan)
    }
}

struct Tabel {
    kolom: Vec<f32>,
    rata: Rata,
    geser: f32,
    batas: Batas,
    jarak: Jarak,
    baris: Vec<BarisTabel>,
}

struct BarisTabel {
    tinggi: f32,
    pasti: bool,
    lewati: usize,
    sel: Vec<Sel>,
}

struct Sel {
    rentang: usize,
    lanjutan: bool,
    batas: Batas,
    jarak: Jarak,
    tegak: Align,
    warna: Option<Color32>,
    blok: Vec<Blok>,
}

// ---------------------------------------------------------------------------
// Gaya (styles.xml) & penomoran (numbering.xml)
// ---------------------------------------------------------------------------

#[derive(Clone, Default, Debug)]
struct GayaHuruf {
    tebal: Option<bool>,
    miring: Option<bool>,
    garis_bawah: Option<bool>,
    coret: Option<bool>,
    kapital: Option<bool>,
    sembunyi: Option<bool>,
    ukuran: Option<f32>,
    warna: Option<Color32>,
}

impl GayaHuruf {
    fn timpa(&mut self, o: &GayaHuruf) {
        macro_rules! t {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f; } )* };
        }
        t!(tebal, miring, garis_bawah, coret, kapital, sembunyi, ukuran, warna);
    }
    fn jadi(&self) -> Huruf {
        Huruf {
            tebal: self.tebal.unwrap_or(false),
            miring: self.miring.unwrap_or(false),
            garis_bawah: self.garis_bawah.unwrap_or(false),
            coret: self.coret.unwrap_or(false),
            kapital: self.kapital.unwrap_or(false),
            sembunyi: self.sembunyi.unwrap_or(false),
            ukuran: self.ukuran.unwrap_or(10.0),
            warna: self.warna.unwrap_or(Color32::BLACK),
        }
    }
}

#[derive(Clone, Default, Debug)]
struct GayaParagraf {
    rata: Option<Rata>,
    sebelum: Option<f32>,
    sesudah: Option<f32>,
    baris: Option<(f32, AturanBaris)>,
    kiri: Option<f32>,
    kanan: Option<f32>,
    pertama: Option<f32>,
    tab: Vec<Tab>,
    pindah_halaman: Option<bool>,
    nomor: Option<(String, usize)>,
}

impl GayaParagraf {
    fn timpa(&mut self, o: &GayaParagraf) {
        macro_rules! t {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* };
        }
        t!(rata, sebelum, sesudah, baris, kiri, kanan, pertama, pindah_halaman, nomor);
        for tb in &o.tab {
            self.tab.retain(|x| (x.pos - tb.pos).abs() > 1.0);
            if tb.jenis != JenisTab::Hapus {
                self.tab.push(*tb);
            }
        }
    }
}

#[derive(Default)]
struct GayaTabel {
    dasar: Option<String>,
    batas: Batas,
    jarak: Jarak,
}

#[derive(Default)]
struct GayaPar {
    dasar: Option<String>,
    par: GayaParagraf,
    huruf: GayaHuruf,
}

#[derive(Default)]
struct Gaya {
    huruf: GayaHuruf,
    par: GayaParagraf,
    paragraf: HashMap<String, GayaPar>,
    karakter: HashMap<String, GayaPar>,
    tabel: HashMap<String, GayaTabel>,
    par_bawaan: Option<String>,
    tabel_bawaan: Option<String>,
}

impl Gaya {
    fn rantai_par<'a>(peta: &'a HashMap<String, GayaPar>, id: &str) -> Vec<&'a GayaPar> {
        let mut hasil = Vec::new();
        let mut kini = Some(id.to_string());
        while let Some(k) = kini {
            let Some(g) = peta.get(&k) else { break };
            if hasil.len() > 12 {
                break;
            }
            hasil.push(g);
            kini = g.dasar.clone();
        }
        hasil.reverse();
        hasil
    }

    fn paragraf(&self, id: Option<&str>) -> (GayaParagraf, GayaHuruf) {
        let mut p = self.par.clone();
        let mut h = self.huruf.clone();
        if let Some(id) = id.or(self.par_bawaan.as_deref()) {
            for g in Gaya::rantai_par(&self.paragraf, id) {
                p.timpa(&g.par);
                h.timpa(&g.huruf);
            }
        }
        (p, h)
    }

    fn karakter(&self, id: &str, h: &mut GayaHuruf) {
        for g in Gaya::rantai_par(&self.karakter, id) {
            h.timpa(&g.huruf);
        }
    }

    fn tabel(&self, id: Option<&str>) -> (Batas, Jarak) {
        let mut b = Batas::default();
        let mut j = Jarak::default();
        let mut rantai = Vec::new();
        let mut kini = id.map(str::to_string).or(self.tabel_bawaan.clone());
        while let Some(k) = kini {
            let Some(g) = self.tabel.get(&k) else { break };
            if rantai.len() > 12 {
                break;
            }
            rantai.push(g);
            kini = g.dasar.clone();
        }
        // Gaya tabel bawaan (biasanya "Table Normal") selalu jadi dasar jarak sel.
        if let Some(d) = self.tabel_bawaan.as_ref().and_then(|d| self.tabel.get(d)) {
            j.timpa(&d.jarak);
        }
        for g in rantai.into_iter().rev() {
            b.timpa(&g.batas);
            j.timpa(&g.jarak);
        }
        (b, j)
    }
}

#[derive(Clone)]
struct Level {
    mulai: i32,
    format: String,
    teks: String,
    par: GayaParagraf,
    huruf: GayaHuruf,
}

#[derive(Default)]
struct Penomoran {
    /// numId -> abstractNumId
    num: HashMap<String, String>,
    abstrak: HashMap<String, Vec<Level>>,
    hitung: HashMap<String, Vec<i32>>,
}

impl Penomoran {
    fn level(&self, num: &str, lvl: usize) -> Option<&Level> {
        self.abstrak.get(self.num.get(num)?)?.get(lvl)
    }

    /// Teks nomor berikutnya untuk (numId, level), mis. "1." atau "a.".
    fn berikut(&mut self, num: &str, lvl: usize) -> Option<String> {
        let abs = self.num.get(num)?.clone();
        let levels = self.abstrak.get(&abs)?.clone();
        let lv = levels.get(lvl)?;
        let c = self.hitung.entry(abs).or_insert_with(|| vec![i32::MIN; 9]);
        for (i, x) in c.iter_mut().enumerate() {
            if i > lvl {
                *x = i32::MIN;
            }
        }
        c[lvl] = if c[lvl] == i32::MIN { lv.mulai } else { c[lvl] + 1 };
        if lv.format == "none" {
            return Some(String::new());
        }
        if lv.format == "bullet" {
            return Some("•".into());
        }
        let mut t = lv.teks.clone();
        for i in (0..9).rev() {
            let pola = format!("%{}", i + 1);
            if t.contains(&pola) {
                let n = if c[i] == i32::MIN { levels.get(i).map(|l| l.mulai).unwrap_or(1) } else { c[i] };
                let fmt = levels.get(i).map(|l| l.format.as_str()).unwrap_or("decimal");
                t = t.replace(&pola, &format_nomor(n, fmt));
            }
        }
        Some(t)
    }
}

fn format_nomor(n: i32, fmt: &str) -> String {
    let n = n.max(0);
    match fmt {
        "lowerLetter" => huruf_nomor(n).to_lowercase(),
        "upperLetter" => huruf_nomor(n),
        "lowerRoman" => romawi(n).to_lowercase(),
        "upperRoman" => romawi(n),
        _ => n.to_string(),
    }
}

fn huruf_nomor(n: i32) -> String {
    if n <= 0 {
        return String::new();
    }
    let c = (b'A' + ((n - 1) % 26) as u8) as char;
    c.to_string().repeat(((n - 1) / 26 + 1) as usize)
}

fn romawi(mut n: i32) -> String {
    let t = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut s = String::new();
    for (v, r) in t {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

// ---------------------------------------------------------------------------
// Pembacaan XML
// ---------------------------------------------------------------------------

fn nama<'a>(n: &Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn atr<'a>(n: &Node<'a, '_>, k: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == k).map(|a| a.value())
}

fn anak<'a, 'i>(n: &Node<'a, 'i>, k: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == k)
}

fn angka(n: &Node, k: &str) -> Option<f32> {
    atr(n, k).and_then(|v| v.trim().parse::<f32>().ok())
}

fn nyala(n: &Node) -> bool {
    !matches!(atr(n, "val"), Some("0" | "false" | "off" | "none"))
}

fn warna_hex(v: &str) -> Option<Color32> {
    if v.len() != 6 {
        return None;
    }
    Color32::from_hex(&format!("#{v}")).ok()
}

fn baca_huruf(rpr: Option<Node>) -> GayaHuruf {
    let mut g = GayaHuruf::default();
    let Some(rpr) = rpr else { return g };
    for c in rpr.children().filter(|c| c.is_element()) {
        match nama(&c) {
            "b" => g.tebal = Some(nyala(&c)),
            "i" => g.miring = Some(nyala(&c)),
            "u" => g.garis_bawah = Some(nyala(&c)),
            "strike" | "dstrike" => g.coret = Some(nyala(&c)),
            "caps" => g.kapital = Some(nyala(&c)),
            "vanish" => g.sembunyi = Some(nyala(&c)),
            "sz" => g.ukuran = angka(&c, "val").map(|v| v / 2.0),
            "color" => g.warna = atr(&c, "val").and_then(warna_hex),
            _ => {}
        }
    }
    g
}

fn baca_par(ppr: Option<Node>) -> GayaParagraf {
    let mut g = GayaParagraf::default();
    let Some(ppr) = ppr else { return g };
    for c in ppr.children().filter(|c| c.is_element()) {
        match nama(&c) {
            "jc" => {
                g.rata = Some(match atr(&c, "val").unwrap_or("left") {
                    "center" => Rata::Tengah,
                    "right" | "end" => Rata::Kanan,
                    "both" | "distribute" => Rata::Penuh,
                    _ => Rata::Kiri,
                })
            }
            "spacing" => {
                if atr(&c, "beforeAutospacing").map(|v| v == "1" || v == "true").unwrap_or(false) {
                    g.sebelum = Some(280.0);
                } else if let Some(v) = angka(&c, "before") {
                    g.sebelum = Some(v);
                }
                if atr(&c, "afterAutospacing").map(|v| v == "1" || v == "true").unwrap_or(false) {
                    g.sesudah = Some(280.0);
                } else if let Some(v) = angka(&c, "after") {
                    g.sesudah = Some(v);
                }
                if let Some(v) = angka(&c, "line") {
                    let aturan = match atr(&c, "lineRule") {
                        Some("exact") => AturanBaris::Pasti,
                        Some("atLeast") => AturanBaris::Minimal,
                        _ => AturanBaris::Otomatis,
                    };
                    g.baris = Some((v, aturan));
                }
            }
            "ind" => {
                if let Some(v) = angka(&c, "left").or(angka(&c, "start")) {
                    g.kiri = Some(v);
                }
                if let Some(v) = angka(&c, "right").or(angka(&c, "end")) {
                    g.kanan = Some(v);
                }
                if let Some(v) = angka(&c, "firstLine") {
                    g.pertama = Some(v);
                }
                if let Some(v) = angka(&c, "hanging") {
                    g.pertama = Some(-v);
                }
            }
            "tabs" => {
                for t in c.children().filter(|t| t.is_element() && nama(t) == "tab") {
                    let Some(pos) = angka(&t, "pos") else { continue };
                    let jenis = match atr(&t, "val").unwrap_or("left") {
                        "center" => JenisTab::Tengah,
                        "right" | "end" | "decimal" => JenisTab::Kanan,
                        "clear" => JenisTab::Hapus,
                        _ => JenisTab::Kiri,
                    };
                    let titik = matches!(atr(&t, "leader"), Some("dot" | "middleDot"));
                    g.tab.push(Tab { pos, jenis, titik });
                }
            }
            "pageBreakBefore" => g.pindah_halaman = Some(nyala(&c)),
            "numPr" => {
                let id = anak(&c, "numId").and_then(|n| atr(&n, "val")).unwrap_or("0").to_string();
                let lvl = anak(&c, "ilvl").and_then(|n| angka(&n, "val")).unwrap_or(0.0) as usize;
                g.nomor = Some((id, lvl.min(8)));
            }
            _ => {}
        }
    }
    g
}

fn baca_garis(n: &Node) -> Garis {
    let v = atr(n, "val").unwrap_or("single");
    if matches!(v, "nil" | "none") {
        return Garis { tebal: 0.0, warna: Color32::BLACK };
    }
    let sz = angka(n, "sz").unwrap_or(4.0);
    let tebal = (sz / 8.0 * 20.0).max(5.0) * if v == "double" { 2.0 } else { 1.0 };
    let warna = atr(n, "color").and_then(warna_hex).unwrap_or(Color32::BLACK);
    Garis { tebal, warna }
}

fn baca_batas(n: Option<Node>) -> Batas {
    let mut b = Batas::default();
    let Some(n) = n else { return b };
    for c in n.children().filter(|c| c.is_element()) {
        let i = match nama(&c) {
            "top" => ATAS,
            "left" | "start" => KIRI,
            "bottom" => BAWAH,
            "right" | "end" => KANAN,
            "insideH" => DALAM_H,
            "insideV" => DALAM_V,
            _ => continue,
        };
        b.0[i] = Some(baca_garis(&c));
    }
    b
}

fn baca_jarak(n: Option<Node>) -> Jarak {
    let mut j = Jarak::default();
    let Some(n) = n else { return j };
    for c in n.children().filter(|c| c.is_element()) {
        let i = match nama(&c) {
            "top" => 0,
            "left" | "start" => 1,
            "bottom" => 2,
            "right" | "end" => 3,
            _ => continue,
        };
        j.0[i] = angka(&c, "w");
    }
    j
}

fn baca_gaya(xml: &str) -> Gaya {
    let mut g = Gaya::default();
    // Bawaan Word bila styles.xml tidak mengatur apa-apa.
    g.huruf.ukuran = Some(10.0);
    let Ok(doc) = roxmltree::Document::parse(xml) else { return g };
    let akar = doc.root_element();
    if let Some(dd) = anak(&akar, "docDefaults") {
        if let Some(r) = anak(&dd, "rPrDefault") {
            g.huruf.timpa(&baca_huruf(anak(&r, "rPr")));
        }
        if let Some(p) = anak(&dd, "pPrDefault") {
            g.par.timpa(&baca_par(anak(&p, "pPr")));
        }
    }
    for s in akar.children().filter(|c| c.is_element() && nama(c) == "style") {
        let Some(id) = atr(&s, "styleId") else { continue };
        let bawaan = matches!(atr(&s, "default"), Some("1" | "true"));
        let dasar = anak(&s, "basedOn").and_then(|b| atr(&b, "val")).map(str::to_string);
        match atr(&s, "type") {
            Some("paragraph") => {
                if bawaan {
                    g.par_bawaan = Some(id.to_string());
                }
                g.paragraf.insert(
                    id.to_string(),
                    GayaPar { dasar, par: baca_par(anak(&s, "pPr")), huruf: baca_huruf(anak(&s, "rPr")) },
                );
            }
            Some("character") => {
                g.karakter.insert(
                    id.to_string(),
                    GayaPar { dasar, par: GayaParagraf::default(), huruf: baca_huruf(anak(&s, "rPr")) },
                );
            }
            Some("table") => {
                if bawaan {
                    g.tabel_bawaan = Some(id.to_string());
                }
                let tp = anak(&s, "tblPr");
                g.tabel.insert(
                    id.to_string(),
                    GayaTabel {
                        dasar,
                        batas: baca_batas(tp.and_then(|t| anak(&t, "tblBorders"))),
                        jarak: baca_jarak(tp.and_then(|t| anak(&t, "tblCellMar"))),
                    },
                );
            }
            _ => {}
        }
    }
    g
}

fn baca_penomoran(xml: &str) -> Penomoran {
    let mut p = Penomoran::default();
    let Ok(doc) = roxmltree::Document::parse(xml) else { return p };
    let akar = doc.root_element();
    for c in akar.children().filter(|c| c.is_element()) {
        match nama(&c) {
            "abstractNum" => {
                let Some(id) = atr(&c, "abstractNumId") else { continue };
                let mut lv: Vec<Level> = Vec::new();
                for l in c.children().filter(|l| l.is_element() && nama(l) == "lvl") {
                    lv.push(Level {
                        mulai: anak(&l, "start").and_then(|s| angka(&s, "val")).unwrap_or(1.0) as i32,
                        format: anak(&l, "numFmt").and_then(|s| atr(&s, "val")).unwrap_or("decimal").to_string(),
                        teks: anak(&l, "lvlText").and_then(|s| atr(&s, "val")).unwrap_or("").to_string(),
                        par: baca_par(anak(&l, "pPr")),
                        huruf: baca_huruf(anak(&l, "rPr")),
                    });
                }
                p.abstrak.insert(id.to_string(), lv);
            }
            "num" => {
                let (Some(id), Some(a)) = (atr(&c, "numId"), anak(&c, "abstractNumId").and_then(|a| atr(&a, "val"))) else {
                    continue;
                };
                p.num.insert(id.to_string(), a.to_string());
            }
            _ => {}
        }
    }
    p
}

struct Pembaca {
    gaya: Gaya,
    nomor: Penomoran,
    /// File pas foto anak (untuk gambar `rIdFotoBI`).
    foto: Option<std::path::PathBuf>,
}

impl Pembaca {
    fn badan(&mut self, n: Node, keluar: &mut Vec<Blok>) {
        for c in n.children().filter(|c| c.is_element()) {
            match nama(&c) {
                "p" => self.paragraf(c, keluar),
                "tbl" => keluar.push(Blok::Tabel(self.tabel(c))),
                "sdt" | "sdtContent" | "customXml" | "ins" => self.badan(c, keluar),
                _ => {}
            }
        }
    }

    fn paragraf(&mut self, p: Node, keluar: &mut Vec<Blok>) {
        let ppr = anak(&p, "pPr");
        let gaya_id = ppr.and_then(|x| anak(&x, "pStyle")).and_then(|s| atr(&s, "val"));
        let (mut gp, mut gh) = self.gaya.paragraf(gaya_id);
        let langsung = baca_par(ppr);
        // Penomoran: gaya level diterapkan sebelum pengaturan langsung.
        let nomor = langsung.nomor.clone().or(gp.nomor.clone()).filter(|(id, _)| id != "0");
        let mut awalan = None;
        if let Some((id, lvl)) = &nomor {
            if let Some(lv) = self.nomor.level(id, *lvl).cloned() {
                gp.timpa(&lv.par);
                let mut hn = gh.clone();
                hn.timpa(&lv.huruf);
                if let Some(t) = self.nomor.berikut(id, *lvl) {
                    awalan = Some((t, hn.jadi()));
                }
            }
        }
        gp.timpa(&langsung);
        let mut tanda = gh.clone();
        tanda.timpa(&baca_huruf(ppr.and_then(|x| anak(&x, "rPr"))));
        let tanda = tanda.jadi();
        // gh dipakai untuk isi; tanda paragraf hanya untuk tinggi baris kosong.
        let _ = &mut gh;

        let mut potong = Vec::new();
        if let Some((t, h)) = awalan {
            if !t.is_empty() {
                potong.push(Potong::Teks(t, h));
                potong.push(Potong::Tab);
            }
        }
        self.isi_paragraf(p, &gh, &mut potong);

        let buat = |potong: Vec<Potong>, sebelum: f32| Paragraf {
            rata: gp.rata.unwrap_or(Rata::Kiri),
            sebelum,
            sesudah: gp.sesudah.unwrap_or(0.0),
            baris: gp.baris.unwrap_or((240.0, AturanBaris::Otomatis)),
            kiri: gp.kiri.unwrap_or(0.0),
            kanan: gp.kanan.unwrap_or(0.0),
            pertama: gp.pertama.unwrap_or(0.0),
            tab: {
                let mut t = gp.tab.clone();
                t.sort_by(|a, b| a.pos.total_cmp(&b.pos));
                t
            },
            tanda: tanda.clone(),
            potong,
        };

        if gp.pindah_halaman == Some(true) {
            keluar.push(Blok::Halaman);
        }
        // Pecah paragraf di setiap pindah halaman.
        let mut kini = Vec::new();
        let mut sebelum = gp.sebelum.unwrap_or(0.0);
        let mut ada_isi = false;
        for x in potong {
            if let Potong::Halaman = x {
                if ada_isi {
                    keluar.push(Blok::Paragraf(buat(std::mem::take(&mut kini), sebelum)));
                    sebelum = 0.0;
                    ada_isi = false;
                }
                keluar.push(Blok::Halaman);
            } else {
                ada_isi = true;
                kini.push(x);
            }
        }
        keluar.push(Blok::Paragraf(buat(kini, sebelum)));
    }

    fn isi_paragraf(&self, n: Node, gh: &GayaHuruf, potong: &mut Vec<Potong>) {
        for c in n.children().filter(|c| c.is_element()) {
            match nama(&c) {
                "r" => self.run(c, gh, potong),
                "hyperlink" | "smartTag" | "ins" | "fldSimple" | "customXml" | "sdt" | "sdtContent" | "moveTo" => {
                    self.isi_paragraf(c, gh, potong)
                }
                _ => {}
            }
        }
    }

    fn run(&self, r: Node, gh: &GayaHuruf, potong: &mut Vec<Potong>) {
        let rpr = anak(&r, "rPr");
        let mut h = gh.clone();
        if let Some(id) = rpr.and_then(|x| anak(&x, "rStyle")).and_then(|s| atr(&s, "val")) {
            self.gaya.karakter(id, &mut h);
        }
        h.timpa(&baca_huruf(rpr));
        let h = h.jadi();
        for c in r.children().filter(|c| c.is_element()) {
            match nama(&c) {
                "t" => {
                    if h.sembunyi {
                        continue;
                    }
                    let t = c.text().unwrap_or("");
                    let t = if h.kapital { t.to_uppercase() } else { t.to_string() };
                    if let Some(Potong::Teks(akhir, hh)) = potong.last_mut() {
                        if *hh == h {
                            akhir.push_str(&t);
                            continue;
                        }
                    }
                    potong.push(Potong::Teks(t, h.clone()));
                }
                "tab" | "ptab" => potong.push(Potong::Tab),
                "br" => match atr(&c, "type") {
                    Some("page") => potong.push(Potong::Halaman),
                    Some("column") => {}
                    _ => potong.push(Potong::Baris),
                },
                "cr" => potong.push(Potong::Baris),
                "noBreakHyphen" => potong.push(Potong::Teks("-".into(), h.clone())),
                "drawing" => {
                    // Hanya gambar "sebaris" yang memakan tempat; gambar melayang dilewati.
                    if let Some(inline) = anak(&c, "inline") {
                        if let Some(e) = anak(&inline, "extent") {
                            let w = angka(&e, "cx").unwrap_or(0.0) / 635.0;
                            let t = angka(&e, "cy").unwrap_or(0.0) / 635.0;
                            if w > 0.0 && t > 0.0 {
                                let pas_foto = inline
                                    .descendants()
                                    .find(|n| n.tag_name().name() == "blip")
                                    .and_then(|b| b.attributes().find(|a| a.name() == "embed").map(|a| a.value().starts_with("rIdFotoBI")))
                                    .unwrap_or(false);
                                potong.push(Potong::Gambar(w, t, if pas_foto { self.foto.clone() } else { None }));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn tabel(&mut self, t: Node) -> Tabel {
        let tp = anak(&t, "tblPr");
        let gaya_id = tp.and_then(|x| anak(&x, "tblStyle")).and_then(|s| atr(&s, "val"));
        let (mut batas, mut jarak) = self.gaya.tabel(gaya_id);
        batas.timpa(&baca_batas(tp.and_then(|x| anak(&x, "tblBorders"))));
        jarak.timpa(&baca_jarak(tp.and_then(|x| anak(&x, "tblCellMar"))));
        let rata = match tp.and_then(|x| anak(&x, "jc")).and_then(|j| atr(&j, "val")) {
            Some("center") => Rata::Tengah,
            Some("right" | "end") => Rata::Kanan,
            _ => Rata::Kiri,
        };
        let geser = tp.and_then(|x| anak(&x, "tblInd")).and_then(|i| angka(&i, "w")).unwrap_or(0.0);
        let mut kolom: Vec<f32> = anak(&t, "tblGrid")
            .map(|g| g.children().filter(|c| c.is_element() && nama(c) == "gridCol").map(|c| angka(&c, "w").unwrap_or(0.0)).collect())
            .unwrap_or_default();

        let mut baris = Vec::new();
        for tr in t.children().filter(|c| c.is_element() && nama(c) == "tr") {
            let trp = anak(&tr, "trPr");
            let th = trp.and_then(|x| anak(&x, "trHeight"));
            let tinggi = th.and_then(|h| angka(&h, "val")).unwrap_or(0.0);
            let pasti = th.and_then(|h| atr(&h, "hRule")) == Some("exact");
            let lewati = trp.and_then(|x| anak(&x, "gridBefore")).and_then(|g| angka(&g, "val")).unwrap_or(0.0) as usize;
            let mut sel = Vec::new();
            for tc in tr.children().filter(|c| c.is_element() && nama(c) == "tc") {
                let tcp = anak(&tc, "tcPr");
                let rentang = tcp.and_then(|x| anak(&x, "gridSpan")).and_then(|g| angka(&g, "val")).unwrap_or(1.0).max(1.0) as usize;
                let lanjutan = tcp
                    .and_then(|x| anak(&x, "vMerge"))
                    .map(|v| atr(&v, "val").map(|x| x != "restart").unwrap_or(true))
                    .unwrap_or(false);
                let tegak = match tcp.and_then(|x| anak(&x, "vAlign")).and_then(|v| atr(&v, "val")) {
                    Some("center") => Align::Center,
                    Some("bottom") => Align::Max,
                    _ => Align::Min,
                };
                let warna = tcp
                    .and_then(|x| anak(&x, "shd"))
                    .and_then(|s| atr(&s, "fill"))
                    .filter(|f| *f != "auto")
                    .and_then(warna_hex)
                    .filter(|w| *w != Color32::WHITE);
                let mut blok = Vec::new();
                self.badan(tc, &mut blok);
                sel.push(Sel {
                    rentang,
                    lanjutan,
                    batas: baca_batas(tcp.and_then(|x| anak(&x, "tcBorders"))),
                    jarak: baca_jarak(tcp.and_then(|x| anak(&x, "tcMar"))),
                    tegak,
                    warna,
                    blok,
                });
                // Lebar sel cadangan bila tblGrid tidak ada.
                let _ = tcp.and_then(|x| anak(&x, "tcW"));
            }
            baris.push(BarisTabel { tinggi, pasti, lewati, sel });
        }

        // Jika tblGrid kosong / kurang, susun dari tcW baris pertama atau bagi rata.
        let perlu = baris.iter().map(|b| b.lewati + b.sel.iter().map(|s| s.rentang).sum::<usize>()).max().unwrap_or(0);
        if kolom.len() < perlu || kolom.iter().all(|w| *w <= 0.0) {
            let total = tp.and_then(|x| anak(&x, "tblW")).and_then(|w| angka(&w, "w")).filter(|w| *w > 0.0).unwrap_or(9000.0);
            kolom = vec![total / perlu.max(1) as f32; perlu.max(1)];
        }
        Tabel { kolom, rata, geser, batas, jarak, baris }
    }
}

fn baca_zip(arsip: &mut zip::ZipArchive<Cursor<&[u8]>>, nama: &str) -> Option<String> {
    let mut f = arsip.by_name(nama).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Membaca file .docx (template) lalu mengisinya dengan `nilai` satu anak.
pub fn baca(template: &[u8], nilai: &std::collections::BTreeMap<String, String>) -> Result<Dokumen, String> {
    let mut arsip = zip::ZipArchive::new(Cursor::new(template)).map_err(|e| format!("File Word tidak valid: {e}"))?;
    let dokumen = baca_zip(&mut arsip, "word/document.xml").ok_or("Isi Word (document.xml) tidak ditemukan.")?;
    let gaya = baca_zip(&mut arsip, "word/styles.xml").map(|s| baca_gaya(&s)).unwrap_or_else(|| {
        let mut g = Gaya::default();
        g.huruf.ukuran = Some(10.0);
        g
    });
    let nomor = baca_zip(&mut arsip, "word/numbering.xml").map(|s| baca_penomoran(&s)).unwrap_or_default();

    let mut tak_dikenal = std::collections::BTreeSet::new();
    let mut terisi = crate::docx::isi_xml(&dokumen, nilai, &mut tak_dikenal);
    let foto = nilai.get(crate::isian::BERKAS_FOTO).map(std::path::PathBuf::from);
    if foto.is_some() {
        terisi = crate::docx::pasang_foto(&terisi, "rIdFotoBI0", 1);
    }
    let doc = roxmltree::Document::parse(&terisi).map_err(|e| format!("Isi Word tidak bisa dibaca: {e}"))?;
    let badan = anak(&doc.root_element(), "body").ok_or("Isi Word tidak punya <w:body>.")?;

    let mut p = Pembaca { gaya, nomor, foto };
    let mut blok = Vec::new();
    p.badan(badan, &mut blok);

    let sect = anak(&badan, "sectPr");
    let ukuran = sect.and_then(|s| anak(&s, "pgSz"));
    let mut lebar = ukuran.and_then(|u| angka(&u, "w")).unwrap_or(11906.0);
    let mut tinggi = ukuran.and_then(|u| angka(&u, "h")).unwrap_or(16838.0);
    if ukuran.and_then(|u| atr(&u, "orient")) == Some("landscape") && lebar < tinggi {
        std::mem::swap(&mut lebar, &mut tinggi);
    }
    let m = sect.and_then(|s| anak(&s, "pgMar"));
    let ambil = |k: &str| m.and_then(|m| angka(&m, k)).map(f32::abs).unwrap_or(1440.0);
    Ok(Dokumen { lebar, tinggi, atas: ambil("top"), bawah: ambil("bottom"), kiri: ambil("left"), kanan: ambil("right"), blok })
}

// ---------------------------------------------------------------------------
// Tata letak
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum Item {
    Teks { pos: Pos2, galley: Arc<Galley> },
    Garis { a: Pos2, b: Pos2, g: Garis },
    Isi { rect: Rect, warna: Color32 },
    Gambar { rect: Rect, sumber: Option<std::path::PathBuf> },
    Titik { a: Pos2, b: Pos2 },
}

impl Item {
    fn geser(&mut self, d: Vec2) {
        match self {
            Item::Teks { pos, .. } => *pos += d,
            Item::Garis { a, b, .. } | Item::Titik { a, b } => {
                *a += d;
                *b += d;
            }
            Item::Isi { rect, .. } | Item::Gambar { rect, .. } => *rect = rect.translate(d),
        }
    }
}

fn geser_semua(items: &mut [Item], d: Vec2) {
    for i in items {
        i.geser(d);
    }
}

struct Penata<'a> {
    /// piksel per twip
    s: f32,
    painter: &'a egui::Painter,
}

fn keluarga(h: &Huruf) -> FontFamily {
    FontFamily::Name(
        match (h.tebal, h.miring) {
            (false, false) => FONT_SERIF,
            (true, false) => FONT_SERIF_TEBAL,
            (false, true) => FONT_SERIF_MIRING,
            (true, true) => FONT_SERIF_TEBAL_MIRING,
        }
        .into(),
    )
}

impl Penata<'_> {
    /// Tinggi satu baris (twip) untuk huruf `h` dengan aturan baris paragraf.
    fn tinggi_baris(&self, h: &Huruf, baris: (f32, AturanBaris)) -> f32 {
        let alami = h.ukuran * 20.0 * 1.15;
        match baris.1 {
            AturanBaris::Otomatis => alami * baris.0 / 240.0,
            AturanBaris::Pasti => baris.0,
            AturanBaris::Minimal => alami.max(baris.0),
        }
    }

    fn format(&self, h: &Huruf, baris: (f32, AturanBaris)) -> TextFormat {
        let px = h.ukuran * 20.0 * self.s;
        let garis = Stroke::new((px * 0.06).max(0.5), h.warna);
        TextFormat {
            font_id: FontId::new(px.max(1.0), keluarga(h)),
            color: h.warna,
            line_height: Some(self.tinggi_baris(h, baris) * self.s),
            underline: if h.garis_bawah { garis } else { Stroke::NONE },
            strikethrough: if h.coret { garis } else { Stroke::NONE },
            valign: Align::Max,
            ..Default::default()
        }
    }

    fn galley(&self, bagian: &[(&str, &Huruf)], p: &Paragraf, lebar: Option<f32>, rata: Rata, awal: f32) -> Arc<Galley> {
        let mut job = LayoutJob::default();
        for (i, (t, h)) in bagian.iter().enumerate() {
            let lead = if i == 0 { (awal * self.s).max(0.0) } else { 0.0 };
            job.append(t, lead, self.format(h, p.baris));
        }
        if let Some(w) = lebar {
            job.wrap.max_width = (w * self.s).max(4.0);
        }
        job.halign = match rata {
            Rata::Tengah => Align::Center,
            Rata::Kanan => Align::Max,
            _ => Align::Min,
        };
        job.justify = rata == Rata::Penuh;
        self.painter.layout_job(job)
    }

    fn paragraf(&self, p: &Paragraf, lebar: f32) -> (Vec<Item>, f32) {
        let mut items = Vec::new();
        let mut y = p.sebelum;
        let lebar_isi = (lebar - p.kiri - p.kanan).max(200.0);
        let tinggi_kosong = self.tinggi_baris(&p.tanda, p.baris);
        let ada_teks = p.potong.iter().any(|x| matches!(x, Potong::Teks(t, _) if !t.is_empty()));
        let khusus = p.potong.iter().any(|x| matches!(x, Potong::Tab | Potong::Gambar(..)));

        if !ada_teks && !khusus {
            let n_baris = 1 + p.potong.iter().filter(|x| matches!(x, Potong::Baris)).count();
            y += tinggi_kosong * n_baris as f32;
        } else if !khusus {
            let mut bagian: Vec<(&str, &Huruf)> = Vec::new();
            let mut terakhir = &p.tanda;
            for x in &p.potong {
                match x {
                    Potong::Teks(t, h) => {
                        bagian.push((t.as_str(), h));
                        terakhir = h;
                    }
                    Potong::Baris => bagian.push(("\n", terakhir)),
                    _ => {}
                }
            }
            let g = self.galley(&bagian, p, Some(lebar_isi), p.rata, p.pertama);
            let ax = match p.rata {
                Rata::Tengah => p.kiri + lebar_isi / 2.0,
                Rata::Kanan => p.kiri + lebar_isi,
                _ => p.kiri,
            };
            let mut x0 = ax;
            if p.pertama < 0.0 {
                x0 += p.pertama;
            }
            let h = g.rect.height() / self.s;
            items.push(Item::Teks { pos: Pos2::new(x0, y), galley: g });
            y += h.max(tinggi_kosong);
        } else {
            y += self.paragraf_tab(p, lebar_isi, y, &mut items);
        }
        y += p.sesudah;
        (items, y)
    }

    /// Paragraf berisi tab / gambar: disusun per baris, per potongan.
    fn paragraf_tab(&self, p: &Paragraf, lebar_isi: f32, y0: f32, items: &mut Vec<Item>) -> f32 {
        let tinggi_kosong = self.tinggi_baris(&p.tanda, p.baris);
        let mut baris: Vec<Vec<&Potong>> = vec![Vec::new()];
        for x in &p.potong {
            match x {
                Potong::Baris => baris.push(Vec::new()),
                Potong::Halaman => {}
                _ => baris.last_mut().unwrap().push(x),
            }
        }
        let batas_kanan = p.kiri + lebar_isi;
        let mut y = y0;
        for (bi, isi) in baris.iter().enumerate() {
            let mut x = p.kiri + if bi == 0 { p.pertama } else { 0.0 };
            let mut tinggi = tinggi_kosong;
            let mut taruh: Vec<(Item, f32)> = Vec::new(); // (item, tinggi) untuk diratakan bawah
            // Kelompokkan menjadi segmen yang dipisah tab.
            let mut segmen: Vec<Vec<&Potong>> = vec![Vec::new()];
            for x in isi {
                if let Potong::Tab = x {
                    segmen.push(Vec::new());
                } else {
                    segmen.last_mut().unwrap().push(x);
                }
            }
            let jumlah = segmen.len();
            let mut tunda: Option<(Tab, f32)> = None;
            for (si, seg) in segmen.iter().enumerate() {
                // Ukur segmen.
                let terakhir = si + 1 == jumlah;
                let mut potongan: Vec<(Option<Arc<Galley>>, f32, f32, Option<std::path::PathBuf>)> = Vec::new(); // galley/gambar, lebar, tinggi
                let mut teks: Vec<(&str, &Huruf)> = Vec::new();
                let sisa = (batas_kanan - x).max(400.0);
                let tutup_teks = |teks: &mut Vec<(&str, &Huruf)>, potongan: &mut Vec<(Option<Arc<Galley>>, f32, f32, Option<std::path::PathBuf>)>| {
                    if teks.is_empty() {
                        return;
                    }
                    let wrap = if terakhir && tunda.map(|t| t.0.jenis == JenisTab::Kiri).unwrap_or(true) { Some(sisa) } else { None };
                    let g = self.galley(teks, p, wrap, Rata::Kiri, 0.0);
                    let w = g.rect.width() / self.s;
                    let h = g.rect.height() / self.s;
                    potongan.push((Some(g), w, h, None));
                    teks.clear();
                };
                for x in seg {
                    match x {
                        Potong::Teks(t, h) => teks.push((t.as_str(), h)),
                        Potong::Gambar(w, h, sumber) => {
                            tutup_teks(&mut teks, &mut potongan);
                            potongan.push((None, *w, *h, sumber.clone()));
                        }
                        _ => {}
                    }
                }
                tutup_teks(&mut teks, &mut potongan);
                let lebar_seg: f32 = potongan.iter().map(|p| p.1).sum();

                // Posisi awal segmen menurut tab sebelumnya.
                let mut mulai = x;
                if let Some((tab, dari)) = tunda.take() {
                    mulai = match tab.jenis {
                        JenisTab::Kanan => (tab.pos - lebar_seg).max(x),
                        JenisTab::Tengah => (tab.pos - lebar_seg / 2.0).max(x),
                        _ => tab.pos.max(x),
                    };
                    if tab.titik && mulai - dari > 120.0 {
                        let yy = y + tinggi_kosong * 0.78;
                        taruh.push((Item::Titik { a: Pos2::new(dari + 40.0, yy), b: Pos2::new(mulai - 40.0, yy) }, 0.0));
                    }
                }
                let mut cx = mulai;
                for (g, w, h, sumber) in potongan {
                    match g {
                        Some(g) => taruh.push((Item::Teks { pos: Pos2::new(cx, y), galley: g }, h)),
                        None => taruh.push((Item::Gambar { rect: Rect::from_min_size(Pos2::new(cx, y), Vec2::new(w, h)), sumber }, h)),
                    }
                    tinggi = tinggi.max(h);
                    cx += w;
                }
                x = cx;

                if !terakhir {
                    // Tab berikutnya.
                    let mut tab = p.tab.iter().find(|t| t.pos > x + 1.0).copied();
                    if p.pertama < 0.0 && x + 1.0 < p.kiri && tab.map(|t| t.pos > p.kiri).unwrap_or(true) {
                        tab = Some(Tab { pos: p.kiri, jenis: JenisTab::Kiri, titik: false });
                    }
                    let tab = tab.unwrap_or(Tab { pos: ((x / 720.0).floor() + 1.0) * 720.0, jenis: JenisTab::Kiri, titik: false });
                    tunda = Some((tab, x));
                    if tab.jenis == JenisTab::Kiri {
                        x = tab.pos.max(x);
                    }
                }
            }
            // Tab di akhir baris (mis. "Nama ........") tetap menggambar titik-titik.
            if let Some((tab, dari)) = tunda {
                if tab.titik && tab.pos - dari > 120.0 {
                    let yy = y + tinggi_kosong * 0.78;
                    taruh.push((Item::Titik { a: Pos2::new(dari + 40.0, yy), b: Pos2::new(tab.pos - 40.0, yy) }, 0.0));
                }
            }
            for (mut it, h) in taruh {
                if h > 0.0 && h < tinggi {
                    it.geser(Vec2::new(0.0, tinggi - h));
                }
                items.push(it);
            }
            y += tinggi;
        }
        y - y0
    }

    fn blok(&self, blok: &[Blok], lebar: f32) -> (Vec<Item>, f32) {
        let mut items = Vec::new();
        let mut y = 0.0;
        for b in blok {
            match b {
                Blok::Paragraf(p) => {
                    let (mut it, h) = self.paragraf(p, lebar);
                    geser_semua(&mut it, Vec2::new(0.0, y));
                    items.extend(it);
                    y += h;
                }
                Blok::Tabel(t) => {
                    for (mut it, h) in self.tabel(t, lebar) {
                        geser_semua(&mut it, Vec2::new(0.0, y));
                        items.extend(it);
                        y += h;
                    }
                }
                Blok::Halaman => {}
            }
        }
        (items, y)
    }

    /// Menyusun tabel per baris. Tiap baris: (item, tinggi), koordinat y mulai 0.
    fn tabel(&self, t: &Tabel, lebar: f32) -> Vec<(Vec<Item>, f32)> {
        let mut tepi = vec![0.0f32];
        for w in &t.kolom {
            tepi.push(tepi.last().unwrap() + w);
        }
        let total = *tepi.last().unwrap();
        let x0 = match t.rata {
            Rata::Kanan => lebar - total,
            Rata::Tengah => (lebar - total) / 2.0,
            _ => t.geser,
        };
        let kol = |i: usize| tepi[i.min(tepi.len() - 1)];

        // Kolom grid mana saja yang "lanjutan gabung" per baris (untuk garis).
        let lanjut: Vec<Vec<bool>> = t
            .baris
            .iter()
            .map(|b| {
                let mut v = vec![false; t.kolom.len() + 1];
                let mut ci = b.lewati;
                for s in &b.sel {
                    for k in ci..(ci + s.rentang).min(v.len()) {
                        v[k] = s.lanjutan;
                    }
                    ci += s.rentang;
                }
                v
            })
            .collect();

        let n = t.baris.len();
        let mut hasil = Vec::new();
        for (ri, b) in t.baris.iter().enumerate() {
            let mut sel_jadi = Vec::new();
            let mut ci = b.lewati;
            let jumlah_sel = b.sel.len();
            for (si, s) in b.sel.iter().enumerate() {
                let xa = x0 + kol(ci);
                let xb = x0 + kol(ci + s.rentang);
                let mut jarak = t.jarak;
                jarak.timpa(&s.jarak);
                let (ma, mk, mb, mn) = (jarak.nilai(0, 0.0), jarak.nilai(1, 108.0), jarak.nilai(2, 0.0), jarak.nilai(3, 108.0));
                let (mut it, h) = if s.lanjutan { (Vec::new(), 0.0) } else { self.blok(&s.blok, (xb - xa - mk - mn).max(100.0)) };
                geser_semua(&mut it, Vec2::new(xa + mk, ma));
                sel_jadi.push((si, ci, xa, xb, it, h + ma + mb));
                ci += s.rentang;
            }
            let isi_maks = sel_jadi.iter().map(|x| x.5).fold(0.0, f32::max);
            let tinggi = if b.pasti { b.tinggi } else { isi_maks.max(b.tinggi) };

            let mut items = Vec::new();
            for (si, ci, xa, xb, mut it, h) in sel_jadi {
                let s = &b.sel[si];
                if let Some(w) = s.warna {
                    items.push(Item::Isi { rect: Rect::from_min_max(Pos2::new(xa, 0.0), Pos2::new(xb, tinggi)), warna: w });
                }
                let sisa = (tinggi - h).max(0.0);
                let dy = match s.tegak {
                    Align::Center => sisa / 2.0,
                    Align::Max => sisa,
                    _ => 0.0,
                };
                geser_semua(&mut it, Vec2::new(0.0, dy));
                items.extend(it);

                let pilih = |sendiri: Option<Garis>, tabel: Option<Garis>| sendiri.or(tabel).filter(|g| g.tebal > 0.0);
                let atas = if s.lanjutan { None } else { pilih(s.batas.0[ATAS], t.batas.0[if ri == 0 { ATAS } else { DALAM_H }]) };
                let bawah_lanjut = ri + 1 < n && lanjut[ri + 1].get(ci).copied().unwrap_or(false);
                let bawah = if bawah_lanjut { None } else { pilih(s.batas.0[BAWAH], t.batas.0[if ri + 1 == n { BAWAH } else { DALAM_H }]) };
                let kiri = pilih(s.batas.0[KIRI], t.batas.0[if si == 0 { KIRI } else { DALAM_V }]);
                let kanan = pilih(s.batas.0[KANAN], t.batas.0[if si + 1 == jumlah_sel { KANAN } else { DALAM_V }]);
                let a = Pos2::new(xa, 0.0);
                let bb = Pos2::new(xb, tinggi);
                if let Some(g) = atas {
                    items.push(Item::Garis { a, b: Pos2::new(bb.x, 0.0), g });
                }
                if let Some(g) = bawah {
                    items.push(Item::Garis { a: Pos2::new(a.x, tinggi), b: bb, g });
                }
                if let Some(g) = kiri {
                    items.push(Item::Garis { a, b: Pos2::new(a.x, tinggi), g });
                }
                if let Some(g) = kanan {
                    items.push(Item::Garis { a: Pos2::new(bb.x, 0.0), b: bb, g });
                }
            }
            hasil.push((items, tinggi));
        }
        hasil
    }

    fn halaman(&self, d: &Dokumen) -> Vec<Vec<Item>> {
        let lebar = d.lebar - d.kiri - d.kanan;
        let batas = d.tinggi - d.bawah;
        let mut halaman: Vec<Vec<Item>> = vec![Vec::new()];
        let mut y = d.atas;
        let geser = |it: &mut Vec<Item>, y: f32| geser_semua(it, Vec2::new(d.kiri, y));
        for b in &d.blok {
            match b {
                Blok::Halaman => {
                    halaman.push(Vec::new());
                    y = d.atas;
                }
                Blok::Paragraf(p) => {
                    let (mut it, h) = self.paragraf(p, lebar);
                    if y + h > batas + 1.0 && y > d.atas + 1.0 {
                        halaman.push(Vec::new());
                        y = d.atas;
                    }
                    geser(&mut it, y);
                    halaman.last_mut().unwrap().extend(it);
                    y += h;
                }
                Blok::Tabel(t) => {
                    for (mut it, h) in self.tabel(t, lebar) {
                        if y + h > batas + 1.0 && y > d.atas + 1.0 {
                            halaman.push(Vec::new());
                            y = d.atas;
                        }
                        geser(&mut it, y);
                        halaman.last_mut().unwrap().extend(it);
                        y += h;
                    }
                }
            }
        }
        // Buang halaman kosong di akhir.
        while halaman.len() > 1 && halaman.last().map(|h| h.is_empty()).unwrap_or(false) {
            halaman.pop();
        }
        halaman
    }
}

// ---------------------------------------------------------------------------
// Tampilan
// ---------------------------------------------------------------------------

/// Gambar semua halaman `d` dengan lebar kertas `lebar_px`.
/// Jika `berdampingan` dan tempatnya cukup, dua halaman ditaruh sebelah-menyebelah.
/// Mengembalikan jumlah halaman.
pub fn tampilkan(ui: &mut egui::Ui, d: &Dokumen, lebar_px: f32, berdampingan: bool) -> usize {
    let s = lebar_px / d.lebar;
    let tinggi_px = d.tinggi * s;
    let halaman = {
        let penata = Penata { s, painter: ui.painter() };
        penata.halaman(d)
    };
    let jarak = 28.0;
    let per_baris = if berdampingan && ui.available_width() >= lebar_px * 2.0 + jarak { 2 } else { 1 };
    let n = halaman.len();

    for awal in (0..n).step_by(per_baris) {
        let akhir = (awal + per_baris).min(n);
        let lebar_baris = lebar_px * (akhir - awal) as f32 + jarak * (akhir - awal - 1) as f32;
        ui.horizontal(|ui| {
            ui.add_space(((ui.available_width() - lebar_baris) / 2.0).max(0.0));
            ui.spacing_mut().item_spacing.x = jarak;
            for (i, items) in halaman.iter().enumerate().take(akhir).skip(awal) {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(lebar_px, tinggi_px + 30.0), egui::Sense::hover());
                let kertas = Rect::from_min_size(rect.min, Vec2::new(lebar_px, tinggi_px));
                if !ui.is_rect_visible(kertas.expand(20.0)) {
                    continue;
                }
                cat_halaman(ui, items, kertas, s);
                let p = ui.painter();
                p.text(
                    Pos2::new(kertas.center().x, kertas.bottom() + 16.0),
                    egui::Align2::CENTER_CENTER,
                    format!("Halaman {} dari {n}", i + 1),
                    FontId::proportional(13.0),
                    Color32::from_gray(130),
                );
            }
        });
        ui.add_space(10.0);
    }
    n
}

/// Gambar satu halaman (hasil `Penata::halaman`) ke kotak kertas di layar, skala `s` px per twip.
fn cat_halaman(ui: &egui::Ui, items: &[Item], kertas: Rect, s: f32) {
    let p = ui.painter();
    p.add(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(40) }.as_shape(kertas, 4.0));
    p.rect_filled(kertas, 4.0, Color32::WHITE);
    p.rect_stroke(kertas, 4.0, Stroke::new(1.0, Color32::from_gray(215)), egui::StrokeKind::Inside);
    let pk = p.with_clip_rect(kertas);
    let o = kertas.min.to_vec2();
    let ke = |q: Pos2| (q.to_vec2() * s + o).to_pos2();
    for it in items {
        match it {
            Item::Isi { rect, warna } => {
                pk.rect_filled(Rect::from_min_max(ke(rect.min), ke(rect.max)), 0.0, *warna);
            }
            _ => {}
        }
    }
    for it in items {
        match it {
            Item::Teks { pos, galley } => pk.galley(ke(*pos), galley.clone(), Color32::BLACK),
            Item::Garis { a, b, g } => {
                pk.line_segment([ke(*a), ke(*b)], Stroke::new((g.tebal * s).max(0.7), g.warna));
            }
            Item::Gambar { rect, sumber: Some(f) } if crate::foto::tekstur(ui.ctx(), f, false).is_some() => {
                let r = Rect::from_min_max(ke(rect.min), ke(rect.max));
                let t = crate::foto::tekstur(ui.ctx(), f, false).unwrap();
                pk.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            Item::Gambar { rect, .. } => {
                let r = Rect::from_min_max(ke(rect.min), ke(rect.max));
                pk.rect_filled(r, 2.0, Color32::from_gray(238));
                pk.rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
                if r.width() > 40.0 && r.height() > 16.0 {
                    pk.text(r.center(), egui::Align2::CENTER_CENTER, "gambar", FontId::proportional((r.height() * 0.3).clamp(8.0, 13.0)), Color32::from_gray(150));
                }
            }
            Item::Titik { a, b } => {
                pk.add(egui::Shape::dotted_line(&[ke(*a), ke(*b)], Color32::BLACK, (60.0 * s).max(3.0), (6.0 * s).max(0.5)));
            }
            Item::Isi { .. } => {}
        }
    }
}

/// Jumlah halaman dokumen setelah ditata.
pub fn jumlah_halaman(ctx: &egui::Context, d: &Dokumen) -> usize {
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
    Penata { s: SKALA_PDF / 20.0, painter: &painter }.halaman(d).len()
}

/// Gambar halaman ke-`indeks` (mulai 0) dari `d` selebar `lebar_px`, rata tengah. Mengembalikan kotak kertasnya.
pub fn tampilkan_halaman(ui: &mut egui::Ui, d: &Dokumen, indeks: usize, lebar_px: f32) -> Rect {
    let s = lebar_px / d.lebar;
    let ukuran = Vec2::new(lebar_px, d.tinggi * s);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ukuran.y), egui::Sense::hover());
    let kertas = Rect::from_center_size(rect.center(), ukuran);
    let halaman = Penata { s, painter: ui.painter() }.halaman(d);
    match halaman.get(indeks) {
        Some(items) => cat_halaman(ui, items, kertas, s),
        None => cat_halaman(ui, &[], kertas, s),
    }
    kertas
}

// ---------------------------------------------------------------------------
// Ekspor PDF (untuk cetak langsung) — memakai tata letak yang sama dengan pratinjau.
// ---------------------------------------------------------------------------

/// Font kertas (Tinos, SIL OFL): (keluarga egui, nama, isi file).
pub const DATA_TINOS: [(&str, &str, &[u8]); 4] = [
    (FONT_SERIF, "Tinos", include_bytes!("../assets/font/Tinos-Regular.ttf")),
    (FONT_SERIF_TEBAL, "TinosBold", include_bytes!("../assets/font/Tinos-Bold.ttf")),
    (FONT_SERIF_MIRING, "TinosItalic", include_bytes!("../assets/font/Tinos-Italic.ttf")),
    (FONT_SERIF_TEBAL_MIRING, "TinosBoldItalic", include_bytes!("../assets/font/Tinos-BoldItalic.ttf")),
];

/// Piksel tata letak per poin saat membuat PDF (lebih besar = posisi huruf lebih teliti).
const SKALA_PDF: f32 = 2.0;

struct HurufPdf {
    face: ttf_parser::Face<'static>,
    data: &'static [u8],
    /// glyph id -> lebar (1/1000 em)
    dipakai: std::collections::BTreeMap<u16, f32>,
}

fn rgb(c: Color32) -> (f32, f32, f32) {
    (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0)
}

/// Tulis satu galley sebagai teks PDF. `pos` dalam twip, `tinggi` = tinggi halaman (poin).
fn teks_pdf(c: &mut pdf_writer::Content, huruf: &mut [HurufPdf], pos: Pos2, galley: &Galley, tinggi: f32) {
    use pdf_writer::{Name, Str};
    let x0 = pos.x / 20.0;
    let y0 = pos.y / 20.0;
    let job = &galley.job;
    let mut karakter = job.text.char_indices();
    let mut font_aktif: Option<(usize, f32)> = None;
    let mut warna_aktif: Option<Color32> = None;
    // Garis bawah: (x awal, x akhir, y, tebal, warna)
    let mut garis: Vec<(f32, f32, f32, f32, Color32)> = Vec::new();
    c.begin_text();
    for baris in &galley.rows {
        for g in &baris.row.glyphs {
            // Cocokkan glyph dengan huruf di teks untuk mengetahui format (font, ukuran, warna).
            let Some(off) = karakter.by_ref().find(|(_, ch)| *ch == g.chr).map(|(i, _)| i) else { continue };
            let Some(bagian) = job.sections.iter().find(|b| b.byte_range.start.0 <= off && off < b.byte_range.end.0).or(job.sections.first()) else {
                continue;
            };
            let f = &bagian.format;
            let idx = match &f.font_id.family {
                FontFamily::Name(n) => DATA_TINOS.iter().position(|(k, _, _)| **k == **n).unwrap_or(0),
                _ => 0,
            };
            let ukuran = f.font_id.size / SKALA_PDF;
            let x = x0 + (baris.pos.x + g.pos.x) / SKALA_PDF;
            let y_atas = y0 + (baris.pos.y + g.pos.y) / SKALA_PDF;
            let y = tinggi - y_atas;
            if f.underline.width > 0.0 {
                let akhir = x + g.advance_width / SKALA_PDF;
                let yg = y - ukuran * 0.12;
                match garis.last_mut() {
                    Some(l) if (l.2 - yg).abs() < 0.01 && (l.1 - x).abs() < 1.0 => l.1 = akhir,
                    _ => garis.push((x, akhir, yg, (ukuran * 0.06).max(0.4), f.color)),
                }
            }
            if g.chr.is_whitespace() {
                continue;
            }
            let h = &mut huruf[idx];
            let Some(gid) = h.face.glyph_index(g.chr) else { continue };
            if font_aktif != Some((idx, ukuran)) {
                let nama = format!("F{idx}");
                c.set_font(Name(nama.as_bytes()), ukuran);
                font_aktif = Some((idx, ukuran));
            }
            if warna_aktif != Some(f.color) {
                let (r, gg, b) = rgb(f.color);
                c.set_fill_rgb(r, gg, b);
                warna_aktif = Some(f.color);
            }
            c.set_text_matrix([1.0, 0.0, 0.0, 1.0, x, y]);
            c.show(Str(&gid.0.to_be_bytes()));
            let upem = h.face.units_per_em() as f32;
            let lebar = h.face.glyph_hor_advance(gid).unwrap_or(0) as f32 * 1000.0 / upem;
            h.dipakai.insert(gid.0, lebar);
        }
    }
    c.end_text();
    for (xa, xb, y, t, w) in garis {
        let (r, g, b) = rgb(w);
        c.set_stroke_rgb(r, g, b);
        c.set_line_width(t);
        c.move_to(xa, y);
        c.line_to(xb, y);
        c.stroke();
    }
}

struct GambarPdf {
    file: std::path::PathBuf,
    jpg: Vec<u8>,
    lebar: u32,
    tinggi: u32,
}

/// Indeks pas foto di daftar gambar PDF (dibaca sekali per file). Hanya JPEG berwarna (RGB).
fn gambar_pdf(daftar: &mut Vec<GambarPdf>, file: &std::path::Path) -> Option<usize> {
    if let Some(i) = daftar.iter().position(|g| g.file == file) {
        return Some(i);
    }
    let jpg = std::fs::read(file).ok()?;
    let r = image::ImageReader::new(std::io::Cursor::new(&jpg)).with_guessed_format().ok()?;
    if r.format() != Some(image::ImageFormat::Jpeg) {
        return None;
    }
    let (lebar, tinggi) = r.into_dimensions().ok()?;
    daftar.push(GambarPdf { file: file.to_path_buf(), jpg, lebar, tinggi });
    Some(daftar.len() - 1)
}

/// Susun semua dokumen (satu dokumen = satu anak) menjadi satu file PDF siap cetak.
pub fn ke_pdf(ctx: &egui::Context, dokumen: &[Dokumen]) -> Result<Vec<u8>, String> {
    ke_pdf_pilih(ctx, dokumen, &|_| true)
}

/// Seperti `ke_pdf`, tetapi hanya halaman yang `pilih(nomor)` bernilai true
/// (nomor halaman berurutan di seluruh dokumen, mulai 0).
pub fn ke_pdf_pilih(ctx: &egui::Context, dokumen: &[Dokumen], pilih: &dyn Fn(usize) -> bool) -> Result<Vec<u8>, String> {
    use pdf_writer::types::{CidFontType, FontFlags, LineCapStyle, SystemInfo};
    use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as KotakPdf, Ref, Str};

    if dokumen.is_empty() {
        return Err("Tidak ada lembar untuk dicetak.".into());
    }
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
    let mut huruf: Vec<HurufPdf> = Vec::new();
    for (_, _, data) in DATA_TINOS {
        let face = ttf_parser::Face::parse(data, 0).map_err(|e| format!("Font tidak bisa dibaca: {e}"))?;
        huruf.push(HurufPdf { face, data, dipakai: Default::default() });
    }

    // 1. Gambar setiap halaman ke content stream.
    let mut halaman: Vec<(f32, f32, Vec<u8>, Vec<usize>)> = Vec::new();
    // Pas foto yang dipakai: (file, isi JPEG, lebar px, tinggi px)
    let mut gambar: Vec<GambarPdf> = Vec::new();
    let mut nomor = 0usize;
    for d in dokumen {
        let penata = Penata { s: SKALA_PDF / 20.0, painter: &painter };
        let lebar = d.lebar / 20.0;
        let tinggi = d.tinggi / 20.0;
        let pt = |p: Pos2| (p.x / 20.0, tinggi - p.y / 20.0);
        for items in penata.halaman(d) {
            nomor += 1;
            if !pilih(nomor - 1) {
                continue;
            }
            let mut c = Content::new();
            let mut dipakai_hal: Vec<usize> = Vec::new();
            for it in &items {
                if let Item::Isi { rect, warna } = it {
                    let (r, g, b) = rgb(*warna);
                    c.set_fill_rgb(r, g, b);
                    let (x, y) = pt(Pos2::new(rect.min.x, rect.max.y));
                    c.rect(x, y, rect.width() / 20.0, rect.height() / 20.0);
                    c.fill_nonzero();
                }
            }
            for it in &items {
                match it {
                    Item::Garis { a, b, g } => {
                        let (r, gg, bb) = rgb(g.warna);
                        c.set_stroke_rgb(r, gg, bb);
                        c.set_line_width((g.tebal / 20.0).max(0.25));
                        let (xa, ya) = pt(*a);
                        let (xb, yb) = pt(*b);
                        c.move_to(xa, ya);
                        c.line_to(xb, yb);
                        c.stroke();
                    }
                    Item::Titik { a, b } => {
                        c.save_state();
                        c.set_stroke_rgb(0.0, 0.0, 0.0);
                        c.set_line_cap(LineCapStyle::RoundCap);
                        c.set_line_width(0.6);
                        c.set_dash_pattern([0.0, 3.0], 0.0);
                        let (xa, ya) = pt(*a);
                        let (xb, yb) = pt(*b);
                        c.move_to(xa, ya);
                        c.line_to(xb, yb);
                        c.stroke();
                        c.restore_state();
                    }
                    Item::Gambar { rect, sumber: Some(f) } if gambar_pdf(&mut gambar, f).is_some() => {
                        let i = gambar_pdf(&mut gambar, f).unwrap();
                        if !dipakai_hal.contains(&i) {
                            dipakai_hal.push(i);
                        }
                        let (x, y) = pt(Pos2::new(rect.min.x, rect.max.y));
                        c.save_state();
                        c.transform([rect.width() / 20.0, 0.0, 0.0, rect.height() / 20.0, x, y]);
                        let n = format!("Im{i}");
                        c.x_object(Name(n.as_bytes()));
                        c.restore_state();
                    }
                    Item::Gambar { rect, .. } => {
                        // Gambar dari Word belum bisa dicetak: diberi kotak tipis sebagai penanda.
                        c.set_stroke_rgb(0.75, 0.75, 0.75);
                        c.set_line_width(0.5);
                        let (x, y) = pt(Pos2::new(rect.min.x, rect.max.y));
                        c.rect(x, y, rect.width() / 20.0, rect.height() / 20.0);
                        c.stroke();
                    }
                    Item::Teks { pos, galley } => teks_pdf(&mut c, &mut huruf, *pos, galley, tinggi),
                    Item::Isi { .. } => {}
                }
            }
            let isi = miniz_oxide::deflate::compress_to_vec_zlib(&c.finish().into_vec(), 6);
            halaman.push((lebar, tinggi, isi, dipakai_hal));
        }
    }
    if halaman.is_empty() {
        return Err("Tidak ada halaman yang dipilih untuk dicetak.".into());
    }

    // 2. Susun objek PDF.
    let mut pdf = Pdf::new();
    let katalog = Ref::new(1);
    let pohon = Ref::new(2);
    let mut berikut = 3;
    let mut ref_baru = || {
        let r = Ref::new(berikut);
        berikut += 1;
        r
    };
    // Font yang benar-benar dipakai: (indeks, ref Type0)
    let mut font_ref: Vec<(usize, Ref)> = Vec::new();
    for (i, h) in huruf.iter().enumerate() {
        if h.dipakai.is_empty() {
            continue;
        }
        let (t0, cid, desk, file) = (ref_baru(), ref_baru(), ref_baru(), ref_baru());
        let nama_ps = format!("Tinos-{}", ["Regular", "Bold", "Italic", "BoldItalic"][i]);
        let nama = Name(nama_ps.as_bytes());
        pdf.type0_font(t0).base_font(nama).encoding_predefined(Name(b"Identity-H")).descendant_font(cid);
        let mut f = pdf.cid_font(cid);
        f.subtype(CidFontType::Type2)
            .base_font(nama)
            .system_info(SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 })
            .font_descriptor(desk)
            .default_width(0.0)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        {
            let mut w = f.widths();
            for (gid, lebar) in &h.dipakai {
                w.consecutive(*gid, [*lebar]);
            }
        }
        f.finish();
        let sk = 1000.0 / h.face.units_per_em() as f32;
        let bb = h.face.global_bounding_box();
        let mut bendera = FontFlags::SERIF | FontFlags::NON_SYMBOLIC;
        if i >= 2 {
            bendera |= FontFlags::ITALIC;
        }
        pdf.font_descriptor(desk)
            .name(nama)
            .flags(bendera)
            .bbox(KotakPdf::new(bb.x_min as f32 * sk, bb.y_min as f32 * sk, bb.x_max as f32 * sk, bb.y_max as f32 * sk))
            .italic_angle(h.face.italic_angle())
            .ascent(h.face.ascender() as f32 * sk)
            .descent(h.face.descender() as f32 * sk)
            .cap_height(h.face.capital_height().unwrap_or(h.face.ascender()) as f32 * sk)
            .stem_v(80.0)
            .font_file2(file);
        let isi_font = miniz_oxide::deflate::compress_to_vec_zlib(h.data, 6);
        pdf.stream(file, &isi_font).filter(Filter::FlateDecode);
        font_ref.push((i, t0));
    }

    let mut ref_halaman = Vec::new();
    let mut ref_gambar = Vec::new();
    for gb in &gambar {
        let r = ref_baru();
        let mut x = pdf.image_xobject(r, &gb.jpg);
        x.filter(Filter::DctDecode);
        x.width(gb.lebar as i32).height(gb.tinggi as i32).bits_per_component(8);
        x.color_space().device_rgb();
        x.finish();
        ref_gambar.push(r);
    }
    for (lebar, tinggi, isi, dipakai) in &halaman {
        let (rh, rk) = (ref_baru(), ref_baru());
        pdf.stream(rk, isi).filter(Filter::FlateDecode);
        let mut hal = pdf.page(rh);
        hal.media_box(KotakPdf::new(0.0, 0.0, *lebar, *tinggi)).parent(pohon).contents(rk);
        {
            let mut sumber = hal.resources();
            let mut fonts = sumber.fonts();
            for (i, r) in &font_ref {
                let n = format!("F{i}");
                fonts.pair(Name(n.as_bytes()), *r);
            }
            fonts.finish();
            if !dipakai.is_empty() {
                let mut xo = sumber.x_objects();
                for i in dipakai {
                    let n = format!("Im{i}");
                    xo.pair(Name(n.as_bytes()), ref_gambar[*i]);
                }
            }
        }
        hal.finish();
        ref_halaman.push(rh);
    }
    pdf.pages(pohon).kids(ref_halaman.iter().copied()).count(ref_halaman.len() as i32);
    pdf.catalog(katalog).pages(pohon);
    Ok(pdf.finish())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn baca_template_bawaan() {
        let t = crate::template::template_bawaan(crate::isian::Kertas::A4);
        let mut nilai = std::collections::BTreeMap::new();
        nilai.insert("nama".to_string(), "BUDI".to_string());
        let d = baca(&t, &nilai).unwrap();
        assert_eq!(d.lebar, 11906.0);
        let halaman = d.blok.iter().filter(|b| matches!(b, Blok::Halaman)).count();
        assert_eq!(halaman, 1, "satu pindah halaman (halaman 2)");
        let tabel = d.blok.iter().filter(|b| matches!(b, Blok::Tabel(_))).count();
        assert!(tabel >= 5);
    }

    #[test]
    fn pdf_dua_anak() {
        let ctx = egui::Context::default();
        crate::tema::pasang_font(&ctx);
        let t = crate::template::template_bawaan(crate::isian::Kertas::A4);
        let mut nilai = std::collections::BTreeMap::new();
        nilai.insert("nama".to_string(), "BUDI SANTOSO".to_string());
        nilai.insert("no_induk".to_string(), "962".to_string());
        let docs = vec![baca(&t, &nilai).unwrap(), baca(&t, &nilai).unwrap()];
        let mut hasil = None;
        let mut o = ctx.run_ui(egui::RawInput::default(), |ui| {
            hasil = Some(ke_pdf(ui.ctx(), &docs));
        });
        o.textures_delta.clear();
        let pdf = hasil.unwrap().unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let teks = String::from_utf8_lossy(&pdf);
        if let Ok(f) = std::env::var("PDF_UJI") {
            std::fs::write(f, &pdf).unwrap();
        }
        assert_eq!(teks.matches("/MediaBox").count(), 4, "2 anak x 2 halaman");

        // Hanya halaman 1 dan 4 (indeks 0 dan 3).
        let mut sebagian = None;
        let mut o = ctx.run_ui(egui::RawInput::default(), |ui| {
            sebagian = Some(ke_pdf_pilih(ui.ctx(), &docs, &|i| i == 0 || i == 3));
        });
        o.textures_delta.clear();
        let pdf = sebagian.unwrap().unwrap();
        assert_eq!(String::from_utf8_lossy(&pdf).matches("/MediaBox").count(), 2);
        let mut kosong = None;
        let mut o = ctx.run_ui(egui::RawInput::default(), |ui| {
            kosong = Some(ke_pdf_pilih(ui.ctx(), &docs, &|_| false));
        });
        o.textures_delta.clear();
        assert!(kosong.unwrap().is_err());
        assert_eq!(jumlah_halaman(&ctx, &docs[0]), 2);
    }

    #[test]
    fn nomor() {
        assert_eq!(format_nomor(3, "lowerLetter"), "c");
        assert_eq!(format_nomor(4, "upperRoman"), "IV");
        assert_eq!(format_nomor(28, "upperLetter"), "BB");
    }
}

