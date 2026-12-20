//! Aturan pengisian: dari data Excel menjadi isian `{{kode}}` di template Word.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::excel::{DataExcel, Siswa};

// ---------------------------------------------------------------------------
// Pengaturan
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AturanKelompok {
    pub nama: String,
    /// Selisih tahun dari tahun ajaran dasar (A = 0, B = -1).
    pub selisih: i32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kertas {
    A4,
    F4,
}

/// Cara memberi nomor urut di lembar.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModeNomorUrut {
    /// Mulai dari 1 di setiap kelompok (A, B, C, ...) per tahun ajaran, urut abjad nama.
    #[default]
    PerKelompok,
    /// Mulai dari 1 di setiap rombel (A1, A2, B1, ...) per tahun ajaran, urut abjad nama.
    PerRombel,
    /// Pakai kolom "No" dari Excel apa adanya.
    IkutiExcel,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModeCetak {
    /// Semua siswa terpilih dalam satu file.
    SatuFile,
    /// Satu file untuk setiap kelompok.
    PerKelompok,
    /// Satu file untuk setiap rombel (A1, A2, ...).
    PerRombel,
    /// Satu file untuk setiap siswa.
    PerSiswa,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Pengaturan {
    pub nama_sekolah: String,
    pub kabupaten: String,
    pub provinsi: String,
    pub kode_pos: String,
    pub kewarganegaraan: String,
    pub bahasa: String,
    pub isi_kosong: String,

    pub tahun_ajaran_otomatis: bool,
    /// Tahun awal tahun ajaran dasar, mis. 2024 untuk 2024/2025.
    pub tahun_ajaran_dasar: i32,
    pub kelompok: Vec<AturanKelompok>,
    /// Hari dan bulan diterima, tahunnya mengikuti tahun ajaran kelompok.
    pub tanggal_diterima: String,

    pub kertas: Kertas,
    pub pakai_template_sendiri: bool,
    pub template_sendiri: String,
    pub mode_cetak: ModeCetak,
    pub folder_hasil: String,

    /// Periksa versi baru di GitHub setiap aplikasi dibuka.
    pub cek_pembaruan: bool,
    /// Pencocokan kolom Excel buatan pengguna: kunci baku -> kunci kolom di file.
    pub peta_kolom: BTreeMap<String, String>,
    pub nomor_urut: ModeNomorUrut,
}

impl Default for Pengaturan {
    fn default() -> Self {
        Self {
            nama_sekolah: String::new(),
            kabupaten: String::new(),
            provinsi: String::new(),
            kode_pos: String::new(),
            kewarganegaraan: "Indonesia".into(),
            bahasa: "Bahasa Indonesia".into(),
            isi_kosong: "-".into(),
            tahun_ajaran_otomatis: true,
            tahun_ajaran_dasar: tahun_ajaran_dari_tanggal(chrono::Local::now().date_naive()),
            kelompok: vec![
                AturanKelompok { nama: "A".into(), selisih: 0 },
                AturanKelompok { nama: "B".into(), selisih: -1 },
            ],
            tanggal_diterima: "15 Juli".into(),
            kertas: Kertas::A4,
            pakai_template_sendiri: false,
            template_sendiri: String::new(),
            mode_cetak: ModeCetak::PerKelompok,
            folder_hasil: String::new(),
            cek_pembaruan: true,
            peta_kolom: BTreeMap::new(),
            nomor_urut: ModeNomorUrut::PerKelompok,
        }
    }
}

/// Juli–Desember masuk tahun ajaran yang dimulai tahun itu; Januari–Juni tahun sebelumnya.
pub fn tahun_ajaran_dari_tanggal(d: NaiveDate) -> i32 {
    if d.month() >= 7 { d.year() } else { d.year() - 1 }
}

pub fn teks_tahun_ajaran(tahun_awal: i32) -> String {
    format!("{}/{}", tahun_awal, tahun_awal + 1)
}

/// Tahun ajaran dasar yang dipakai: otomatis dari tanggal unduh, atau pilihan pengguna.
pub fn tahun_dasar(p: &Pengaturan, data: Option<&DataExcel>) -> i32 {
    if p.tahun_ajaran_otomatis {
        if let Some(t) = data.and_then(|d| d.tanggal_unduh) {
            return tahun_ajaran_dari_tanggal(t);
        }
    }
    p.tahun_ajaran_dasar
}

/// "A1" -> "A", "B2" -> "B", "Kelompok A" -> "A".
pub fn kelompok_dari_rombel(rombel: &str) -> String {
    let r = rombel.trim();
    let r = r
        .strip_prefix("Kelompok")
        .or_else(|| r.strip_prefix("kelompok"))
        .unwrap_or(r)
        .trim();
    r.chars()
        .find(|c| c.is_alphabetic())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

pub fn selisih_kelompok(p: &Pengaturan, kelompok: &str) -> i32 {
    p.kelompok
        .iter()
        .find(|k| k.nama.trim().eq_ignore_ascii_case(kelompok))
        .map(|k| k.selisih)
        .unwrap_or(0)
}

/// Grup penomoran anak: (kelompok atau rombel, tahun ajaran). `None` = ikuti Excel.
pub fn grup_nomor(p: &Pengaturan, dasar: i32, s: &Siswa) -> Option<(String, i32)> {
    let t = tahun_siswa(p, dasar, s);
    match p.nomor_urut {
        ModeNomorUrut::PerKelompok => Some((kelompok_dari_rombel(&s.rombel()), t)),
        ModeNomorUrut::PerRombel => Some((s.rombel().trim().to_uppercase(), t)),
        ModeNomorUrut::IkutiExcel => None,
    }
}

/// Kunci urut abjad: nama (tanpa beda huruf besar/kecil & spasi ganda), lalu NISN/NIPD agar tetap.
fn kunci_abjad(s: &Siswa) -> (String, String) {
    let nama = s.nama().split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    (nama, s.id())
}

/// Nomor urut anak di grupnya (1, 2, 3, ...). `None` jika mengikuti Excel.
pub fn nomor_urut(s: &Siswa, p: &Pengaturan, data: &DataExcel, dasar: i32) -> Option<usize> {
    let g = grup_nomor(p, dasar, s)?;
    let k = kunci_abjad(s);
    let sebelum = data
        .siswa
        .iter()
        .filter(|x| grup_nomor(p, dasar, x).as_ref() == Some(&g) && kunci_abjad(x) < k)
        .count();
    Some(sebelum + 1)
}

/// Urutkan anak untuk dicetak: per grup (kelompok/rombel, tahun), lalu abjad nama.
/// Jika nomor urut mengikuti Excel, urutan Excel dipertahankan.
pub fn urutkan_cetak(siswa: &mut [&Siswa], p: &Pengaturan, dasar: i32) {
    if p.nomor_urut == ModeNomorUrut::IkutiExcel {
        return;
    }
    siswa.sort_by_cached_key(|s| (grup_nomor(p, dasar, s), kunci_abjad(s)));
}

/// Tahun awal tahun ajaran untuk seorang siswa berdasarkan kelompoknya.
pub fn tahun_siswa(p: &Pengaturan, dasar: i32, s: &Siswa) -> i32 {
    dasar + selisih_kelompok(p, &kelompok_dari_rombel(&s.rombel()))
}

// ---------------------------------------------------------------------------
// Daftar isian
// ---------------------------------------------------------------------------

pub struct DefIsian {
    pub kode: &'static str,
    pub label: &'static str,
    pub bagian: &'static str,
}

const fn d(kode: &'static str, label: &'static str, bagian: &'static str) -> DefIsian {
    DefIsian { kode, label, bagian }
}

pub const BAGIAN: &[&str] = &[
    "Kepala Lembar",
    "Identitas Anak",
    "Alamat",
    "Keluarga & Kesehatan",
    "Ayah",
    "Ibu",
    "Wali",
    "Mutasi",
    "Keterangan Lain",
];

pub const DAFTAR_ISIAN: &[DefIsian] = &[
    d("nama_sekolah", "Nama Sekolah", "Kepala Lembar"),
    d("no_induk", "No. Induk", "Kepala Lembar"),
    d("no_urut", "No. Urut", "Kepala Lembar"),
    d("kelompok", "Kelompok", "Kepala Lembar"),
    d("rombel", "Rombel", "Kepala Lembar"),
    d("tahun_ajaran", "Tahun Pelajaran", "Kepala Lembar"),
    d("tahun_awal", "Tahun Pelajaran (tahun awal)", "Kepala Lembar"),
    d("tahun_akhir", "Tahun Pelajaran (tahun akhir)", "Kepala Lembar"),
    d("nama", "Nama Lengkap", "Identitas Anak"),
    d("nama_panggilan", "Nama Panggilan", "Identitas Anak"),
    d("jenis_kelamin", "Jenis Kelamin", "Identitas Anak"),
    d("tempat_lahir", "Tempat Lahir", "Identitas Anak"),
    d("tanggal_lahir", "Tanggal Lahir", "Identitas Anak"),
    d("ttl", "Tempat dan Tanggal Lahir", "Identitas Anak"),
    d("nisn", "NISN", "Identitas Anak"),
    d("nik", "NIK", "Identitas Anak"),
    d("no_kk", "No. KK", "Identitas Anak"),
    d("akta_lahir", "No. Akta Lahir", "Identitas Anak"),
    d("agama", "Agama", "Identitas Anak"),
    d("kewarganegaraan", "Kewarganegaraan", "Identitas Anak"),
    d("bahasa", "Bahasa Sehari-hari", "Identitas Anak"),
    d("hp", "No. HP", "Identitas Anak"),
    d("alamat_jalan", "Jalan", "Alamat"),
    d("alamat_rt_rw", "RT / RW / Dusun", "Alamat"),
    d("desa", "Desa / Kelurahan", "Alamat"),
    d("kecamatan", "Kecamatan", "Alamat"),
    d("kabupaten", "Kabupaten", "Alamat"),
    d("provinsi", "Provinsi", "Alamat"),
    d("kode_pos", "Kode Pos", "Alamat"),
    d("alamat_lengkap", "Alamat Lengkap", "Alamat"),
    d("jenis_tinggal", "Tinggal Bersama", "Alamat"),
    d("anak_ke", "Anak Ke-", "Keluarga & Kesehatan"),
    d("saudara_kandung", "Jumlah Saudara Kandung", "Keluarga & Kesehatan"),
    d("saudara_tiri", "Jumlah Saudara Tiri", "Keluarga & Kesehatan"),
    d("saudara_angkat", "Jumlah Saudara Angkat", "Keluarga & Kesehatan"),
    d("yatim_piatu", "Yatim / Piatu / Yatim Piatu", "Keluarga & Kesehatan"),
    d("gol_darah", "Golongan Darah", "Keluarga & Kesehatan"),
    d("penyakit", "Penyakit yang Pernah Diderita", "Keluarga & Kesehatan"),
    d("imunisasi", "Imunisasi yang Pernah Diterima", "Keluarga & Kesehatan"),
    d("ciri_khusus", "Ciri-ciri Khusus", "Keluarga & Kesehatan"),
    d("berat_badan", "Berat Badan (kg)", "Keluarga & Kesehatan"),
    d("tinggi_badan", "Tinggi Badan (cm)", "Keluarga & Kesehatan"),
    d("lingkar_kepala", "Lingkar Kepala (cm)", "Keluarga & Kesehatan"),
    d("ayah_nama", "Nama Ayah", "Ayah"),
    d("ayah_ttl", "Tempat & Tgl Lahir Ayah", "Ayah"),
    d("ayah_agama", "Agama Ayah", "Ayah"),
    d("ayah_kewarganegaraan", "Kewarganegaraan Ayah", "Ayah"),
    d("ayah_pendidikan", "Pendidikan Ayah", "Ayah"),
    d("ayah_pekerjaan", "Pekerjaan Ayah", "Ayah"),
    d("ayah_penghasilan", "Penghasilan Ayah", "Ayah"),
    d("ayah_alamat", "Alamat Ayah", "Ayah"),
    d("ayah_hp", "HP Ayah", "Ayah"),
    d("ibu_nama", "Nama Ibu", "Ibu"),
    d("ibu_ttl", "Tempat & Tgl Lahir Ibu", "Ibu"),
    d("ibu_agama", "Agama Ibu", "Ibu"),
    d("ibu_kewarganegaraan", "Kewarganegaraan Ibu", "Ibu"),
    d("ibu_pendidikan", "Pendidikan Ibu", "Ibu"),
    d("ibu_pekerjaan", "Pekerjaan Ibu", "Ibu"),
    d("ibu_penghasilan", "Penghasilan Ibu", "Ibu"),
    d("ibu_alamat", "Alamat Ibu", "Ibu"),
    d("ibu_hp", "HP Ibu", "Ibu"),
    d("wali_nama", "Nama Wali", "Wali"),
    d("wali_ttl", "Tempat & Tgl Lahir Wali", "Wali"),
    d("wali_agama", "Agama Wali", "Wali"),
    d("wali_pendidikan", "Pendidikan Wali", "Wali"),
    d("wali_pekerjaan", "Pekerjaan Wali", "Wali"),
    d("wali_alamat", "Alamat Wali", "Wali"),
    d("tanggal_diterima", "Diterima Tanggal", "Mutasi"),
    d("kelompok_diterima", "Ditempatkan di Kelompok", "Mutasi"),
    d("asal_tk", "Berasal dari TK", "Mutasi"),
    d("tanggal_keluar", "Meninggalkan TK Tanggal", "Mutasi"),
    d("alasan_keluar", "Karena (Pindah / Melanjutkan)", "Mutasi"),
    d("keluar_ke", "Pindah / Melanjutkan ke", "Mutasi"),
    d("jarak", "Jarak Rumah ke TK", "Keterangan Lain"),
    d("transportasi", "Pergi ke TK dengan", "Keterangan Lain"),
];

const BULAN: [&str; 12] = [
    "Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September",
    "Oktober", "November", "Desember",
];

pub fn tanggal_indonesia(s: &str) -> String {
    let t = s.trim();
    let tgl = t
        .get(..10)
        .and_then(|x| NaiveDate::parse_from_str(x, "%Y-%m-%d").ok())
        .or_else(|| NaiveDate::parse_from_str(t, "%d/%m/%Y").ok())
        .or_else(|| NaiveDate::parse_from_str(t, "%d-%m-%Y").ok());
    match tgl {
        Some(d) => format!("{} {} {}", d.day(), BULAN[d.month0() as usize], d.year()),
        None => t.to_string(),
    }
}

fn buang_awalan(s: &str, awalan: &[&str]) -> String {
    let t = s.trim();
    for a in awalan {
        if let Some(sisa) = t.strip_prefix(a) {
            return sisa.trim().to_string();
        }
    }
    t.to_string()
}

fn gabung(bagian: &[String], pemisah: &str) -> String {
    bagian
        .iter()
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(pemisah)
}

/// Hitung semua nilai isian untuk satu siswa (belum termasuk ubahan manual).
pub fn hitung_isian(s: &Siswa, p: &Pengaturan, data: &DataExcel, dasar: i32) -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, String> = BTreeMap::new();
    let mut set = |k: &str, v: String| {
        m.insert(k.to_string(), v.trim().to_string());
    };

    let rombel = s.rombel();
    let kelompok = kelompok_dari_rombel(&rombel);
    let tahun = dasar + selisih_kelompok(p, &kelompok);

    set(
        "nama_sekolah",
        if p.nama_sekolah.trim().is_empty() { data.sekolah.clone() } else { p.nama_sekolah.clone() },
    );
    set("no_induk", s.ambil(&["NIPD", "No Induk"]));
    set(
        "no_urut",
        match nomor_urut(s, p, data, dasar) {
            Some(n) => n.to_string(),
            None => s.ambil(&["No"]),
        },
    );
    set("kelompok", kelompok.clone());
    set("rombel", rombel);
    set("tahun_ajaran", teks_tahun_ajaran(tahun));
    set("tahun_awal", tahun.to_string());
    set("tahun_akhir", (tahun + 1).to_string());

    // Identitas anak
    set("nama", s.nama());
    set("nama_panggilan", String::new());
    let jk_asli = s.ambil(&["JK", "Jenis Kelamin"]);
    let jk = match jk_asli.to_uppercase().as_str() {
        "L" | "LK" | "LAKI-LAKI" | "LAKI LAKI" | "LAKI" | "PRIA" => "Laki-laki".to_string(),
        "P" | "PR" | "PEREMPUAN" | "WANITA" => "Perempuan".to_string(),
        _ => jk_asli,
    };
    set("jenis_kelamin", jk);
    let tempat = s.ambil(&["Tempat Lahir"]);
    let tgl = tanggal_indonesia(&s.ambil(&["Tanggal Lahir"]));
    set("tempat_lahir", tempat.clone());
    set("tanggal_lahir", tgl.clone());
    set("ttl", gabung(&[tempat, tgl], ", "));
    set("nisn", s.ambil(&["NISN"]));
    set("nik", s.ambil(&["NIK"]));
    set("no_kk", s.ambil(&["No KK"]));
    set("akta_lahir", s.ambil(&["No Registrasi Akta Lahir"]));
    let agama = s.ambil(&["Agama"]);
    set("agama", agama.clone());
    set("kewarganegaraan", p.kewarganegaraan.clone());
    set("bahasa", p.bahasa.clone());
    let hp = s.ambil(&["HP", "Telepon"]);
    set("hp", hp.clone());

    // Alamat
    let jalan = s.ambil(&["Alamat"]);
    let rt = s.ambil(&["RT"]);
    let rw = s.ambil(&["RW"]);
    let dusun = s.ambil(&["Dusun"]);
    let rt_rw = gabung(
        &[
            if rt.is_empty() { String::new() } else { format!("RT {rt}") },
            if rw.is_empty() { String::new() } else { format!("RW {rw}") },
        ],
        " / ",
    );
    let dusun_teks = if dusun.is_empty() { String::new() } else { format!("Dusun {dusun}") };
    set("alamat_jalan", jalan.clone());
    set("alamat_rt_rw", gabung(&[rt_rw.clone(), dusun_teks.clone()], ", "));
    let desa = s.ambil(&["Kelurahan", "Desa"]);
    set("desa", desa.clone());
    let kecamatan = {
        let k = buang_awalan(&s.ambil(&["Kecamatan"]), &["Kec."]);
        if k.is_empty() { data.kecamatan.clone() } else { k }
    };
    set("kecamatan", kecamatan.clone());
    let kabupaten = if p.kabupaten.trim().is_empty() { data.kabupaten.clone() } else { p.kabupaten.clone() };
    let provinsi = if p.provinsi.trim().is_empty() { data.provinsi.clone() } else { p.provinsi.clone() };
    set("kabupaten", kabupaten);
    set("provinsi", provinsi);
    let kode_pos = {
        let k = s.ambil(&["Kode Pos"]);
        if k.is_empty() || k == "0" { p.kode_pos.clone() } else { k }
    };
    set("kode_pos", kode_pos);
    let alamat_lengkap = gabung(
        &[
            jalan,
            rt_rw,
            dusun_teks,
            if desa.is_empty() { String::new() } else { format!("Desa {desa}") },
            if kecamatan.is_empty() { String::new() } else { format!("Kec. {kecamatan}") },
        ],
        ", ",
    );
    set("alamat_lengkap", alamat_lengkap.clone());
    set("jenis_tinggal", s.ambil(&["Jenis Tinggal"]));

    // Keluarga & kesehatan
    set("anak_ke", s.ambil(&["Anak ke-berapa"]));
    set("saudara_kandung", s.ambil(&["Jml. Saudara Kandung", "Jumlah Saudara Kandung"]));
    set("saudara_tiri", String::new());
    set("saudara_angkat", String::new());
    let meninggal = |x: &str| x.to_lowercase().contains("meninggal");
    let ayah_kerja = s.ambil(&["Data Ayah/Pekerjaan"]);
    let ibu_kerja = s.ambil(&["Data Ibu/Pekerjaan"]);
    let yatim = match (meninggal(&ayah_kerja), meninggal(&ibu_kerja)) {
        (true, true) => "Yatim Piatu",
        (true, false) => "Yatim",
        (false, true) => "Piatu",
        _ => "",
    };
    set("yatim_piatu", yatim.to_string());
    set("gol_darah", String::new());
    set("penyakit", String::new());
    set("imunisasi", String::new());
    let khusus = s.ambil(&["Kebutuhan Khusus"]);
    set(
        "ciri_khusus",
        if khusus.eq_ignore_ascii_case("tidak ada") { String::new() } else { khusus },
    );
    let angka = |x: String| if x == "0" { String::new() } else { x };
    set("berat_badan", angka(s.ambil(&["Berat Badan"])));
    set("tinggi_badan", angka(s.ambil(&["Tinggi Badan"])));
    set("lingkar_kepala", angka(s.ambil(&["Lingkar Kepala"])));

    // Orang tua & wali
    for (awalan, grup) in [("ayah", "Data Ayah"), ("ibu", "Data Ibu"), ("wali", "Data Wali")] {
        let nama = s.ambil(&[&format!("{grup}/Nama")]);
        let ada = !nama.is_empty();
        let ambil = |k: &str| if ada { s.ambil(&[&format!("{grup}/{k}")]) } else { String::new() };
        let tahun_lahir = ambil("Tahun Lahir");
        set(&format!("{awalan}_nama"), nama.clone());
        set(
            &format!("{awalan}_ttl"),
            if tahun_lahir.is_empty() || tahun_lahir == "0" { String::new() } else { format!("Tahun {tahun_lahir}") },
        );
        set(&format!("{awalan}_agama"), if ada { agama.clone() } else { String::new() });
        set(&format!("{awalan}_kewarganegaraan"), if ada { p.kewarganegaraan.clone() } else { String::new() });
        set(&format!("{awalan}_pendidikan"), ambil("Jenjang Pendidikan"));
        set(&format!("{awalan}_pekerjaan"), ambil("Pekerjaan"));
        set(&format!("{awalan}_penghasilan"), ambil("Penghasilan"));
        set(&format!("{awalan}_alamat"), if ada { alamat_lengkap.clone() } else { String::new() });
        set(&format!("{awalan}_hp"), if ada && awalan == "ayah" { hp.clone() } else { String::new() });
    }

    // Mutasi
    set(
        "tanggal_diterima",
        if p.tanggal_diterima.trim().is_empty() {
            String::new()
        } else {
            format!("{} {}", p.tanggal_diterima.trim(), tahun)
        },
    );
    set("kelompok_diterima", kelompok);
    set("asal_tk", s.ambil(&["Sekolah Asal"]));
    set("tanggal_keluar", String::new());
    set("alasan_keluar", String::new());
    set("keluar_ke", String::new());

    // Keterangan lain
    let jarak = s.ambil(&["Jarak Rumah ke Sekolah (KM)", "Jarak Rumah ke Sekolah"]);
    set("jarak", if jarak.is_empty() { jarak } else { format!("{jarak} km") });
    set("transportasi", s.ambil(&["Alat Transportasi"]));

    debug_assert!(DAFTAR_ISIAN.iter().all(|d| m.contains_key(d.kode)));
    m
}

/// Kode isian pas foto: `{{foto}}`.
pub const KODE_FOTO: &str = "foto";
/// Kunci tersembunyi berisi lokasi file foto (bukan kode isian).
pub const BERKAS_FOTO: &str = "__berkas_foto";
/// Pengganti `{{foto}}` jika anak punya foto; paragrafnya lalu diganti gambar.
pub const PENANDA_FOTO: &str = "\u{E000}FOTO\u{E000}";
/// Tulisan di kotak foto jika anak belum punya foto.
pub const TANPA_FOTO: &str = "Photo\n3 x 4";

/// Nilai akhir: hasil hitung + ubahan manual, isian kosong diganti `isi_kosong`.
pub fn isian_akhir(
    s: &Siswa,
    p: &Pengaturan,
    data: &DataExcel,
    dasar: i32,
    ubahan: &HashMap<String, BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut m = hitung_isian(s, p, data, dasar);
    for d in DAFTAR_ISIAN {
        m.entry(d.kode.to_string()).or_default();
    }
    if let Some(u) = ubahan.get(&s.id()) {
        for (k, v) in u {
            m.insert(k.clone(), v.clone());
        }
    }
    for v in m.values_mut() {
        if v.trim().is_empty() {
            *v = p.isi_kosong.clone();
        }
    }
    match crate::foto::berkas(&s.id()) {
        Some(f) => {
            m.insert(KODE_FOTO.into(), PENANDA_FOTO.into());
            m.insert(BERKAS_FOTO.into(), f.to_string_lossy().into_owned());
        }
        None => {
            m.insert(KODE_FOTO.into(), TANPA_FOTO.into());
        }
    }
    m
}

// ---------------------------------------------------------------------------
// Isian yang biasanya diisi manual (tidak ada di Excel Dapodik)
// ---------------------------------------------------------------------------

pub struct IsianManual {
    pub kode: &'static str,
    pub label: &'static str,
    pub ikon: &'static str,
    pub contoh: &'static str,
    /// Pilihan cepat (kosong = ketik bebas).
    pub pilihan: &'static [&'static str],
    /// Boleh disalin ke anak lain (mis. imunisasi), bukan data pribadi (mis. nama panggilan).
    pub bisa_disamakan: bool,
}

const fn m(
    kode: &'static str,
    label: &'static str,
    ikon: &'static str,
    contoh: &'static str,
    pilihan: &'static [&'static str],
    bisa_disamakan: bool,
) -> IsianManual {
    IsianManual { kode, label, ikon, contoh, pilihan, bisa_disamakan }
}

pub const ISIAN_MANUAL: &[IsianManual] = &[
    m("nama_panggilan", "Nama panggilan", "smile-circle", "contoh: Karim", &[], false),
    m("gol_darah", "Golongan darah", "heart-pulse", "pilih salah satu", &["A", "B", "AB", "O", "Belum tahu"], false),
    m("imunisasi", "Imunisasi yang pernah diterima", "shield-check", "contoh: BCG, Polio, DPT, Campak", &["BCG, Polio, DPT, Hepatitis B, Campak", "Lengkap"], true),
    m("penyakit", "Penyakit yang pernah diderita", "medical-kit", "contoh: Tidak ada", &["Tidak ada"], true),
    m("ciri_khusus", "Ciri-ciri khusus", "star", "contoh: Tidak ada", &["Tidak ada"], true),
    m("hp", "No. HP orang tua", "smartphone", "contoh: 0812 3456 7890", &[], false),
    m("saudara_tiri", "Jumlah saudara tiri", "users-group-rounded", "contoh: 0", &["0", "1", "2"], true),
    m("saudara_angkat", "Jumlah saudara angkat", "users-group-rounded", "contoh: 0", &["0", "1", "2"], true),
    m("asal_tk", "Pindahan dari TK", "buildings", "kosongkan jika bukan pindahan", &[], false),
];

/// Untuk setiap kolom Excel: kode isian yang memakainya (kosong = tidak dipakai aplikasi).
/// Dihitung dengan "anak uji" yang setiap kolomnya berisi tanda unik, lalu dilihat tanda mana
/// yang muncul di hasil isian.
pub fn sumber_kolom(data: &DataExcel, p: &Pengaturan) -> HashMap<String, Vec<&'static str>> {
    let tanda = |i: usize| format!("\u{E000}{i}\u{E001}");
    let mut uji = Siswa::default();
    for (i, k) in data.kolom.iter().enumerate() {
        uji.kolom.insert(k.kunci.clone(), tanda(i));
    }
    for (baku, sumber) in &data.peta_aktif {
        if let Some(i) = data.kolom.iter().position(|k| k.kunci == *sumber) {
            uji.kolom.insert(baku.clone(), tanda(i));
        }
    }
    let hasil = hitung_isian(&uji, p, data, tahun_dasar(p, Some(data)));
    data.kolom
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let t = tanda(i);
            let kode = DAFTAR_ISIAN.iter().filter(|d| hasil.get(d.kode).is_some_and(|v| v.contains(&t))).map(|d| d.kode).collect();
            (k.kunci.clone(), kode)
        })
        .collect()
}

pub fn label_isian(kode: &str) -> &'static str {
    DAFTAR_ISIAN.iter().find(|d| d.kode == kode).map(|d| d.label).unwrap_or("")
}

#[cfg(test)]
mod test {
    use super::*;

    fn anak(nama: &str, rombel: &str, no: &str) -> Siswa {
        let mut s = Siswa::default();
        s.kolom.insert("nama".into(), nama.into());
        s.kolom.insert("rombel saat ini".into(), rombel.into());
        s.kolom.insert("no".into(), no.into());
        s.kolom.insert("nipd".into(), format!("{nama}{rombel}"));
        s
    }

    #[test]
    fn nomor_urut_per_kelompok_dan_rombel() {
        let mut data = DataExcel::default();
        data.siswa = vec![
            anak("Citra", "A1", "1"),
            anak("ani", "A2", "2"),
            anak("Budi", "B1", "3"),
            anak("Dodi", "A1", "4"),
            anak("Ayu", "B2", "5"),
            anak("Eka", "C1", "6"),
        ];
        let mut p = Pengaturan::default();
        p.tahun_ajaran_otomatis = false;
        p.tahun_ajaran_dasar = 2025;
        let no = |p: &Pengaturan, i: usize| hitung_isian(&data.siswa[i], p, &data, 2025)["no_urut"].clone();
        // Per kelompok: A = ani, Citra, Dodi; B = Ayu, Budi; C = Eka (kelompok baru ikut otomatis)
        assert_eq!([no(&p, 1), no(&p, 0), no(&p, 3)], ["1", "2", "3"]);
        assert_eq!([no(&p, 4), no(&p, 2)], ["1", "2"]);
        assert_eq!(no(&p, 5), "1");
        p.nomor_urut = ModeNomorUrut::PerRombel;
        assert_eq!([no(&p, 0), no(&p, 3), no(&p, 1)], ["1", "2", "1"]);
        p.nomor_urut = ModeNomorUrut::IkutiExcel;
        assert_eq!(no(&p, 3), "4");

        p.nomor_urut = ModeNomorUrut::PerKelompok;
        let mut urut: Vec<&Siswa> = data.siswa.iter().collect();
        urutkan_cetak(&mut urut, &p, 2025);
        let nama: Vec<String> = urut.iter().map(|s| s.nama()).collect();
        assert_eq!(nama, ["ani", "Citra", "Dodi", "Ayu", "Budi", "Eka"]);
    }

    #[test]
    fn kolom_dipakai_dan_tidak() {
        let mut data = DataExcel::default();
        for (k, l) in [("nama", "Nama"), ("tanggal lahir", "Tanggal Lahir"), ("data ayah/nama", "Data Ayah / Nama"), ("data ayah/pekerjaan", "Data Ayah / Pekerjaan"), ("bank", "Bank")] {
            data.kolom.push(crate::excel::KolomExcel { kunci: k.into(), label: l.into() });
        }
        let m = sumber_kolom(&data, &Pengaturan::default());
        assert_eq!(m["nama"], vec!["nama"]);
        assert!(m["tanggal lahir"].contains(&"ttl"));
        assert_eq!(m["data ayah/pekerjaan"], vec!["ayah_pekerjaan"]);
        assert!(m["bank"].is_empty());
    }
}
