//! Membaca file Excel "Daftar Peserta Didik" hasil unduhan Dapodik.
//!
//! Header Dapodik terdiri dari dua baris: baris pertama berisi judul kolom
//! (misalnya "Data Ayah") dan baris kedua berisi sub-judul ("Nama",
//! "Pekerjaan", ...). Keduanya digabung menjadi kunci seperti
//! `data ayah/nama` supaya mudah dicari.
//!
//! Nama kolom dari sumber lain sering berbeda ("Nama Lengkap", "Tgl Lahir",
//! "Nama Ayah", "Pekerjaan Ibu", ...). Semua disamakan ke nama baku lewat
//! [`normalisasi_kunci`], dan sisanya bisa dicocokkan sendiri oleh pengguna
//! (lihat [`terapkan_peta`]).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use calamine::{Data, Reader, open_workbook_auto};
use chrono::NaiveDate;

#[derive(Clone, Debug, Default)]
pub struct Siswa {
    /// Kunci kolom (huruf kecil) -> isi sel.
    pub kolom: HashMap<String, String>,
    /// Nomor baris di sheet (mulai 0 = baris 1), untuk menyimpan perubahan ke file.
    pub baris: u32,
}

impl Siswa {
    /// Ambil nilai dari kolom pertama yang ditemukan di antara beberapa nama alternatif.
    pub fn ambil(&self, nama: &[&str]) -> String {
        for n in nama {
            if let Some(v) = self.kolom.get(&normalisasi_kunci(n)) {
                if !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
        }
        String::new()
    }

    /// Kunci unik siswa, dipakai untuk menyimpan isian tambahan.
    pub fn id(&self) -> String {
        let nipd = self.ambil(&["NIPD"]);
        if !nipd.is_empty() {
            return format!("nipd:{nipd}");
        }
        let nik = self.ambil(&["NIK"]);
        if !nik.is_empty() {
            return format!("nik:{nik}");
        }
        format!("nama:{}", self.ambil(&["Nama"]))
    }

    /// Kolom yang dipakai sebagai pengenal anak ini (foto & isian tersambung ke sini),
    /// jadi tidak boleh diubah dari aplikasi. NIPD selalu dikunci.
    pub fn kolom_terkunci(&self, kunci: &str) -> bool {
        let pakai = if !self.ambil(&["NIPD"]).is_empty() { "" } else if !self.ambil(&["NIK"]).is_empty() { "nik" } else { "nama" };
        kunci == "nipd" || kunci == pakai
    }

    pub fn nama(&self) -> String {
        self.ambil(&["Nama"])
    }

    /// Kode rombel tanpa awalan sekolah, mis. "TK A1" -> "A1". Isi asli tetap ada di tab Data Excel.
    pub fn rombel(&self) -> String {
        kode_rombel(&self.ambil(&["Rombel Saat Ini", "Rombel", "Kelas"]))
    }
}

/// Awalan nama rombel yang bukan bagian dari kode kelompok.
const AWALAN_ROMBEL: [&str; 11] =
    ["KELOMPOK", "KELAS", "ROMBEL", "PAUD", "KEL", "TKLB", "TK", "KB", "RA", "BA", "SPS"];

/// Ambil kode rombel: "TK A1" -> "A1", "Kelompok B 2" -> "B2", "TK-B3" -> "B3", "TKA1" -> "A1", "A1" -> "A1".
/// Jika tidak dikenali, dikembalikan apa adanya.
pub fn kode_rombel(asli: &str) -> String {
    let r = asli.trim();
    if r.is_empty() {
        return String::new();
    }
    let besar = r.to_uppercase();
    // Pisah per kata (spasi, -, _, ., /), lalu buang awalan yang dikenal.
    let mut kata: Vec<&str> = besar.split(|c: char| c.is_whitespace() || "-_./".contains(c)).filter(|k| !k.is_empty()).collect();
    while kata.len() > 1 && AWALAN_ROMBEL.contains(&kata[0]) {
        kata.remove(0);
    }
    let mut gabung: String = kata.concat();
    // Awalan yang menempel tanpa spasi, mis. "TKA1" (hanya jika sisanya tetap berupa kode huruf+angka).
    for a in AWALAN_ROMBEL {
        if let Some(sisa) = gabung.strip_prefix(a) {
            if kode_sah(sisa) {
                gabung = sisa.to_string();
                break;
            }
        }
    }
    if kode_sah(&gabung) { gabung } else { r.to_string() }
}

/// Kode sah: 1 huruf diikuti angka (boleh tanpa angka), mis. "A", "A1", "B12".
fn kode_sah(k: &str) -> bool {
    let mut c = k.chars();
    matches!(c.next(), Some(h) if h.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_digit())
}

/// Satu kolom di file Excel, urut seperti di file.
#[derive(Clone, Debug, Default)]
pub struct KolomExcel {
    /// Kunci baku (dipakai `Siswa::ambil`).
    pub kunci: String,
    /// Judul kolom seperti tertulis di Excel.
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub struct DataExcel {
    /// Semua kolom yang ada di file, urut seperti di Excel.
    pub kolom: Vec<KolomExcel>,
    pub nama_file: String,
    pub sekolah: String,
    pub kecamatan: String,
    pub kabupaten: String,
    pub provinsi: String,
    pub tanggal_unduh: Option<NaiveDate>,
    pub siswa: Vec<Siswa>,
    pub peringatan: Vec<String>,
    /// Pencocokan kolom yang sedang dipakai: (kunci baku, kunci kolom Excel).
    pub peta_aktif: Vec<(String, String)>,
    /// Nama sheet tempat data dibaca.
    pub lembar: String,
    /// Kunci kolom -> nomor kolom di sheet (mulai 0 = kolom A).
    pub sel_kolom: HashMap<String, u32>,
}


/// Perubahan satu sel yang belum disimpan ke file Excel.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct UbahSel {
    pub asli: String,
    pub baru: String,
}

/// Terapkan perubahan yang belum disimpan (id anak -> kunci kolom -> perubahan) ke data yang dibaca,
/// supaya tampilan dan cetakan langsung memakai nilai baru.
pub fn terapkan_ubahan_excel(data: &mut DataExcel, ubahan: &HashMap<String, BTreeMap<String, UbahSel>>) {
    let peta = data.peta_aktif.clone();
    for s in &mut data.siswa {
        let Some(u) = ubahan.get(&s.id()) else { continue };
        for (k, ub) in u {
            s.kolom.insert(k.clone(), ub.baru.clone());
            for (baku, sumber) in &peta {
                if sumber == k {
                    s.kolom.insert(baku.clone(), ub.baru.clone());
                }
            }
        }
    }
}

/// Rapikan judul kolom: huruf kecil, tanda baca dibuang, spasi tunggal. "/" dipertahankan
/// sebagai pemisah grup ("data ayah/nama").
fn rapikan(s: &str) -> String {
    let t: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '/' { c } else { ' ' })
        .collect();
    t.split('/')
        .map(|b| b.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|b| !b.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Nama lain yang sering dipakai untuk kolom yang sama: (nama baku, [nama lain]).
const NAMA_LAIN: &[(&str, &[&str])] = &[
    ("nama", &["nama lengkap", "nama siswa", "nama peserta didik", "nama anak", "nama pd", "nama murid", "nama anak didik"]),
    ("nipd", &["nis", "no induk", "nomor induk", "no induk sekolah", "nomor induk sekolah", "no induk siswa", "nomor induk siswa"]),
    ("jk", &["jenis kelamin", "l/p", "kelamin", "jenis kelamin l/p", "gender", "lp"]),
    ("tempat lahir", &["tmp lahir", "tempat lhr", "tmpt lahir"]),
    ("tanggal lahir", &["tgl lahir", "tgl lhr", "tanggal lhr", "tgl lahir dd mm yyyy"]),
    ("rombel saat ini", &["rombel", "kelas", "rombongan belajar", "kelompok", "kelompok belajar", "rombel kelas"]),
    ("kelurahan", &["desa", "desa/kelurahan", "kelurahan/desa", "desa kelurahan", "kelurahan desa"]),
    ("alamat", &["alamat jalan", "jalan", "alamat rumah", "alamat lengkap"]),
    ("hp", &["no hp", "nomor hp", "no hp ortu", "no hp orang tua", "no wa", "nomor wa", "whatsapp", "no whatsapp"]),
    ("telepon", &["telp", "no telp", "no telepon", "nomor telepon"]),
    ("no kk", &["nomor kk", "no kartu keluarga", "nomor kartu keluarga", "kk"]),
    ("nik", &["nik siswa", "nik anak", "nik peserta didik", "no nik"]),
    ("anak ke berapa", &["anak ke", "anak keberapa"]),
    ("jml saudara kandung", &["jumlah saudara kandung", "saudara kandung", "jml saudara"]),
    ("jarak rumah ke sekolah km", &["jarak rumah ke sekolah", "jarak", "jarak ke sekolah", "jarak rumah"]),
    ("alat transportasi", &["transportasi", "moda transportasi", "kendaraan"]),
    ("no registrasi akta lahir", &["no akta lahir", "nomor akta lahir", "akta lahir", "no akta kelahiran", "nomor akta kelahiran"]),
    ("sekolah asal", &["asal sekolah", "asal tk", "tk asal"]),
    ("berat badan", &["bb", "berat badan kg"]),
    ("tinggi badan", &["tb", "tinggi badan cm"]),
    ("lingkar kepala", &["lingkar kepala cm"]),
    ("no", &["nomor", "no urut", "nomor urut"]),
];

/// Kunci baku orang tua: "nama ayah", "ayah/nama", "pekerjaan ibu kandung" → "data ayah/nama", dst.
fn kunci_orang_tua(k: &str) -> Option<String> {
    let kata: Vec<&str> = k.split(['/', ' ']).collect();
    if k.contains("wali kelas") {
        return None;
    }
    let grup = ["ayah", "ibu", "wali"].into_iter().find(|g| kata.contains(g))?;
    let ada = |w: &str| kata.contains(&w);
    let ada2 = |a: &str, b: &str| kata.windows(2).any(|x| x[0] == a && x[1] == b);
    let bidang = if ada("nama") {
        "nama"
    } else if ada2("tahun", "lahir") || ada2("thn", "lahir") {
        "tahun lahir"
    } else if ada2("tanggal", "lahir") || ada2("tgl", "lahir") {
        "tanggal lahir"
    } else if ada2("tempat", "lahir") {
        "tempat lahir"
    } else if ada("pendidikan") {
        "jenjang pendidikan"
    } else if ada("pekerjaan") || ada("kerja") {
        "pekerjaan"
    } else if ada("penghasilan") || ada("gaji") {
        "penghasilan"
    } else if ada("nik") {
        "nik"
    } else if ada("hp") || ada("telepon") || ada("telp") || ada("wa") {
        "hp"
    } else if ada("agama") {
        "agama"
    } else {
        return None;
    };
    Some(format!("data {grup}/{bidang}"))
}

/// Kunci baku sebuah judul kolom (juga dipakai untuk mencari, jadi "Tgl Lahir" = "Tanggal Lahir").
pub fn normalisasi_kunci(s: &str) -> String {
    let k = rapikan(s);
    if let Some(o) = kunci_orang_tua(&k) {
        return o;
    }
    let tanpa_grup = k.rsplit('/').next().unwrap_or(&k);
    for (baku, lain) in NAMA_LAIN {
        if k == *baku || lain.contains(&k.as_str()) || (k.contains('/') && (tanpa_grup == *baku || lain.contains(&tanpa_grup))) {
            // "identitas/nama lengkap" → "nama", tapi "data ayah/..." sudah ditangani di atas.
            return baku.to_string();
        }
    }
    k
}

/// Kolom penting yang bisa dicocokkan sendiri jika namanya tidak dikenali: (kunci baku, label).
pub const KOLOM_PENTING: &[(&str, &str)] = &[
    ("nama", "Nama anak"),
    ("nipd", "No. Induk (NIPD)"),
    ("nisn", "NISN"),
    ("jk", "Jenis kelamin"),
    ("tempat lahir", "Tempat lahir"),
    ("tanggal lahir", "Tanggal lahir"),
    ("rombel saat ini", "Rombel / kelompok"),
    ("agama", "Agama"),
    ("alamat", "Alamat / jalan"),
    ("rt", "RT"),
    ("rw", "RW"),
    ("dusun", "Dusun"),
    ("kelurahan", "Desa / kelurahan"),
    ("kecamatan", "Kecamatan"),
    ("kode pos", "Kode pos"),
    ("hp", "No. HP"),
    ("nik", "NIK anak"),
    ("no kk", "No. KK"),
    ("anak ke berapa", "Anak ke-berapa"),
    ("jml saudara kandung", "Jumlah saudara kandung"),
    ("data ayah/nama", "Nama ayah"),
    ("data ayah/tahun lahir", "Tahun lahir ayah"),
    ("data ayah/jenjang pendidikan", "Pendidikan ayah"),
    ("data ayah/pekerjaan", "Pekerjaan ayah"),
    ("data ibu/nama", "Nama ibu"),
    ("data ibu/tahun lahir", "Tahun lahir ibu"),
    ("data ibu/jenjang pendidikan", "Pendidikan ibu"),
    ("data ibu/pekerjaan", "Pekerjaan ibu"),
    ("data wali/nama", "Nama wali"),
    ("berat badan", "Berat badan"),
    ("tinggi badan", "Tinggi badan"),
    ("alat transportasi", "Alat transportasi"),
    ("jarak rumah ke sekolah km", "Jarak rumah ke sekolah"),
    ("sekolah asal", "Sekolah asal"),
];

/// Kolom penting yang tidak ada di file (belum dicocokkan).
pub fn kolom_hilang(data: &DataExcel) -> Vec<(&'static str, &'static str)> {
    KOLOM_PENTING
        .iter()
        .copied()
        .filter(|(k, _)| !data.kolom.iter().any(|c| c.kunci == *k) && !data.peta_aktif.iter().any(|(b, _)| b == k))
        .collect()
}

/// Terapkan pencocokan kolom buatan pengguna: kunci baku ← kunci kolom di Excel.
pub fn terapkan_peta(data: &mut DataExcel, peta: &BTreeMap<String, String>) {
    for (baku, sumber) in peta {
        if sumber.is_empty() || !data.kolom.iter().any(|c| c.kunci == *sumber) {
            continue;
        }
        for s in &mut data.siswa {
            if let Some(v) = s.kolom.get(sumber).cloned() {
                s.kolom.insert(baku.clone(), v);
            }
        }
        if !data.kolom.iter().any(|c| c.kunci == *baku) {
            // Kolom baku dianggap ada (berisi salinan kolom sumber) tetapi tidak ditampilkan dua kali.
            data.peta_aktif.push((baku.clone(), sumber.clone()));
        }
    }
}

fn sel_ke_teks(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                f.to_string()
            }
        }
        Data::Bool(b) => if *b { "Ya" } else { "Tidak" }.to_string(),
        Data::DateTime(dt) => {
            // Nomor seri Excel: hari sejak 1899-12-30.
            let dasar = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
            let hari = dt.as_f64().floor() as i64;
            dasar
                .checked_add_signed(chrono::Duration::days(hari))
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default()
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(_) => String::new(),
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

pub fn baca_excel(path: &Path) -> Result<DataExcel, String> {
    let mut wb = open_workbook_auto(path).map_err(|e| format!("File tidak bisa dibuka: {e}"))?;
    // Pakai sheet pertama yang punya baris judul kolom yang dikenali.
    let mut pilihan: Option<(Vec<Vec<String>>, usize, String, (u32, u32))> = None;
    let nama_sheet = wb.sheet_names().to_vec();
    let n_sheet = nama_sheet.len();
    for i in 0..n_sheet {
        let Some(Ok(range)) = wb.worksheet_range_at(i) else { continue };
        let baris: Vec<Vec<String>> = range.rows().map(|r| r.iter().map(sel_ke_teks).collect()).collect();
        if let Some(h) = cari_header(&baris) {
            pilihan = Some((baris, h, nama_sheet[i].clone(), range.start().unwrap_or((0, 0))));
            break;
        }
    }
    let Some((baris, idx_header, lembar, (r0, c0))) = pilihan else {
        return Err(if n_sheet == 0 {
            "File Excel tidak memiliki sheet.".into()
        } else {
            "Judul kolom tidak ditemukan. Pastikan ada kolom \"Nama\" dan beberapa kolom lain seperti NISN, Tanggal Lahir, atau Rombel di baris judul.".into()
        });
    };

    let nama_file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut d = dari_baris(&baris, idx_header, nama_file)?;
    d.lembar = lembar;
    for s in &mut d.siswa {
        s.baris += r0;
    }
    for c in d.sel_kolom.values_mut() {
        *c += c0;
    }
    Ok(d)
}

/// Olah isi sheet (sudah jadi teks) mulai dari baris judul `idx_header`.
fn dari_baris(baris: &[Vec<String>], idx_header: usize, nama_file: String) -> Result<DataExcel, String> {
    let mut hasil = DataExcel { nama_file, ..Default::default() };

    // Informasi sekolah dari baris-baris di atas header.
    for r in &baris[..idx_header] {
        let teks = r.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>();
        for c in &teks {
            let k = normalisasi_kunci(c);
            if let Some(t) = c.trim().strip_prefix("Tanggal Unduh:") {
                let t = t.trim();
                hasil.tanggal_unduh = t.get(..10).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
            } else if k.starts_with("kecamatan ") && k.contains("kabupaten") {
                for bagian in c.split(',') {
                    let b = bagian.trim();
                    if let Some(x) = b.strip_prefix("Kecamatan") {
                        hasil.kecamatan = buang_awalan(x, &["Kec."]);
                    } else if let Some(x) = b.strip_prefix("Kabupaten") {
                        hasil.kabupaten = buang_awalan(x, &["Kab.", "Kota"]);
                    } else if let Some(x) = b.strip_prefix("Provinsi") {
                        hasil.provinsi = buang_awalan(x, &["Prov."]);
                    }
                }
            } else if hasil.sekolah.is_empty()
                && !k.starts_with("daftar")
                && !k.starts_with("pengunduh")
                && (k.starts_with("tk ")
                    || k.starts_with("ra ")
                    || k.starts_with("kb ")
                    || k.starts_with("paud")
                    || k.starts_with("sd")
                    || k.starts_with("sps"))
            {
                hasil.sekolah = c.trim().to_string();
            }
        }
    }

    let header = &baris[idx_header];
    let kol_nama = header
        .iter()
        .position(|c| normalisasi_kunci(c) == "nama")
        .unwrap_or(1);

    // Apakah baris berikutnya adalah sub-header? (kolom Nama kosong, tapi ada isi lain)
    let sub = baris.get(idx_header + 1);
    let ada_sub = sub
        .map(|r| {
            r.get(kol_nama).map(|c| c.is_empty()).unwrap_or(true) && r.iter().any(|c| !c.is_empty())
        })
        .unwrap_or(false);

    let lebar = baris.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut kunci_kolom = Vec::with_capacity(lebar);
    let mut grup = String::new();
    for i in 0..lebar {
        let atas = header.get(i).cloned().unwrap_or_default();
        if !atas.is_empty() {
            grup = atas.clone();
        }
        let bawah = if ada_sub {
            sub.and_then(|r| r.get(i)).cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let satu = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let (k, label) = if !bawah.is_empty() {
            (normalisasi_kunci(&format!("{grup}/{bawah}")), format!("{} / {}", satu(&grup), satu(&bawah)))
        } else {
            (normalisasi_kunci(&atas), satu(&atas))
        };
        if !k.is_empty() && !hasil.kolom.iter().any(|c| c.kunci == k) {
            hasil.kolom.push(KolomExcel { kunci: k.clone(), label });
            hasil.sel_kolom.insert(k.clone(), i as u32);
        }
        kunci_kolom.push(k);
    }

    let mulai = idx_header + if ada_sub { 2 } else { 1 };
    for (i, r) in baris.iter().enumerate().skip(mulai) {
        let nama = r.get(kol_nama).cloned().unwrap_or_default();
        if nama.trim().is_empty() {
            continue;
        }
        let mut s = Siswa { baris: i as u32, ..Default::default() };
        for (j, k) in kunci_kolom.iter().enumerate() {
            if k.is_empty() {
                continue;
            }
            let v = r.get(j).cloned().unwrap_or_default();
            s.kolom.entry(k.clone()).or_insert(v);
        }
        if s.rombel().is_empty() {
            hasil
                .peringatan
                .push(format!("Baris {}: {} belum punya rombel/kelompok.", i + 1, nama));
        }
        hasil.siswa.push(s);
    }

    if hasil.siswa.is_empty() {
        return Err("Tidak ada data siswa di file ini.".into());
    }
    let hilang: Vec<&str> = kolom_hilang(&hasil)
        .into_iter()
        .filter(|(k, _)| ["tanggal lahir", "rombel saat ini", "jk", "tempat lahir", "data ayah/nama", "data ibu/nama"].contains(k))
        .map(|(_, l)| l)
        .collect();
    if !hilang.is_empty() {
        hasil.peringatan.insert(
            0,
            format!("Kolom {} tidak ditemukan. Cocokkan sendiri lewat tombol \"Cocokkan kolom\" di Beranda.", hilang.join(", ")),
        );
    }
    Ok(hasil)
}

/// Baris judul kolom: punya kolom nama anak dan minimal 3 kolom lain yang dikenali.
fn cari_header(baris: &[Vec<String>]) -> Option<usize> {
    baris.iter().take(40).position(|r| {
        let kunci: Vec<String> = r.iter().filter(|c| !c.trim().is_empty()).map(|c| normalisasi_kunci(c)).collect();
        let dikenal = kunci
            .iter()
            .filter(|k| KOLOM_PENTING.iter().any(|(b, _)| b == k) || k.starts_with("data ayah") || k.starts_with("data ibu"))
            .count();
        kunci.iter().any(|k| k == "nama") && dikenal >= 4
    })
}

#[cfg(test)]
mod test {
    use super::*;

    fn b(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn nama_kolom_berbeda() {
        assert_eq!(normalisasi_kunci("Nama Lengkap"), "nama");
        assert_eq!(normalisasi_kunci("Tgl. Lahir"), "tanggal lahir");
        assert_eq!(normalisasi_kunci("Jml. Saudara\nKandung"), "jml saudara kandung");
        assert_eq!(normalisasi_kunci("Nama Ayah Kandung"), "data ayah/nama");
        assert_eq!(normalisasi_kunci("Pekerjaan Ibu"), "data ibu/pekerjaan");
        assert_eq!(normalisasi_kunci("Data Ayah/Jenjang Pendidikan"), "data ayah/jenjang pendidikan");
        assert_eq!(normalisasi_kunci("Desa/Kelurahan"), "kelurahan");
        assert_eq!(normalisasi_kunci("Anak ke-berapa"), "anak ke berapa");
        assert_eq!(normalisasi_kunci("Wali Kelas"), "wali kelas");
        assert_eq!(normalisasi_kunci("Nama di KIP"), "nama di kip");
    }

    #[test]
    fn excel_satu_baris_judul() {
        let baris = vec![
            b(&["DAFTAR SISWA TK CERIA"]),
            b(&[]),
            b(&["No", "Nama Lengkap", "L/P", "Tempat Lahir", "Tgl Lahir", "Kelas", "Nama Ayah", "Pekerjaan Ayah", "Nama Ibu", "Hobi"]),
            b(&["1", "SITI AMINAH", "P", "Bandung", "05/03/2020", "B1", "Ahmad", "Petani", "Rina", "Menari"]),
            b(&["2", "BUDI", "L", "Garut", "2019-11-02", "B2", "Joko", "Guru", "Sri", ""]),
        ];
        let h = cari_header(&baris).unwrap();
        assert_eq!(h, 2);
        let d = dari_baris(&baris, h, "uji.xlsx".into()).unwrap();
        assert_eq!(d.siswa.len(), 2);
        let s = &d.siswa[0];
        assert_eq!(s.nama(), "SITI AMINAH");
        assert_eq!(s.rombel(), "B1");
        for (asli, kode) in [
            ("TK A1", "A1"), ("TK B3", "B3"), ("tk a2", "A2"), ("TK-B1", "B1"), ("TKA1", "A1"),
            ("Kelompok A", "A"), ("Kelompok B 2", "B2"), ("KB A1", "A1"), ("A1", "A1"), ("B", "B"),
            ("Bintang", "Bintang"), ("", ""),
        ] {
            assert_eq!(kode_rombel(asli), kode, "{asli}");
        }
        assert_eq!(s.ambil(&["Tanggal Lahir"]), "05/03/2020");
        assert_eq!(s.ambil(&["Data Ayah/Pekerjaan"]), "Petani");
        assert_eq!(s.ambil(&["Data Ibu/Nama"]), "Rina");
        assert_eq!(d.kolom.len(), 10);
        assert_eq!(d.kolom[9].label, "Hobi");
        assert_eq!(d.kolom[9].kunci, "hobi");
    }

    #[test]
    fn cocokkan_kolom_sendiri() {
        let baris = vec![
            b(&["Nama", "NISN", "Tanggal Lahir", "Kelas", "Agama", "Wkt Lahir Ayah"]),
            b(&["ANI", "1", "2020-01-01", "A1", "Islam", "1990"]),
        ];
        let mut d = dari_baris(&baris, 0, "x".into()).unwrap();
        assert!(kolom_hilang(&d).iter().any(|(k, _)| *k == "data ayah/tahun lahir"));
        let mut peta = BTreeMap::new();
        peta.insert("data ayah/tahun lahir".to_string(), "wkt lahir ayah".to_string());
        terapkan_peta(&mut d, &peta);
        assert_eq!(d.siswa[0].ambil(&["Data Ayah/Tahun Lahir"]), "1990");
    }
}
