//! Tampilan aplikasi: sidebar navigasi di kiri, bilah judul di atas, dan
//! halaman Beranda, Data Anak, Pratinjau, Cetak, Pengaturan, Bantuan.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Galley, Layout, Margin, Pos2, Rect, Sense, Stroke,
    TextEdit, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::cetak::{HasilCetak, baca_template, cetak, dokumen_cetak};
use crate::pembaruan::{self, Keadaan, Pembaruan};
use crate::printer;
use crate::docx::kode_di_template;
use crate::excel::{DataExcel, KOLOM_PENTING, Siswa, baca_excel, kolom_hilang, terapkan_peta};
use crate::isian::{
    AturanKelompok, BAGIAN, DAFTAR_ISIAN, ISIAN_MANUAL, Kertas, ModeCetak, Pengaturan, hitung_isian, isian_akhir,
    kelompok_dari_rombel, tahun_ajaran_dari_tanggal, tahun_dasar, tahun_siswa, tanggal_indonesia,
    teks_tahun_ajaran,
};
use crate::pratinjau::{self, Dokumen};
use crate::tema::*;
use crate::template::template_bawaan;

mod dialog_cetak;
mod pembuka;

const KUNCI_SIMPAN: &str = "buku_induk_v1";
const LEBAR_SIDEBAR: f32 = 248.0;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Tersimpan {
    pengaturan: Pengaturan,
    /// id siswa -> (kode isian -> nilai yang diketik manual)
    ubahan: HashMap<String, BTreeMap<String, String>>,
    file_excel: String,
    /// Perubahan isi kolom Excel yang belum disimpan ke file: id anak -> kunci kolom -> perubahan.
    ubahan_excel: HashMap<String, BTreeMap<String, crate::excel::UbahSel>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Halaman {
    Beranda,
    DataAnak,
    Pratinjau,
    Cetak,
    Pengaturan,
    Riwayat,
    Bantuan,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabDetail {
    Lengkapi,
    Semua,
    Excel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabPengaturan {
    TahunAjaran,
    Sekolah,
    Otomatis,
    Lembar,
    Pembaruan,
    Cadangan,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FilterLengkap {
    Semua,
    Belum,
    Lengkap,
}

/// Anak mana yang ditampilkan atau dicetak.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Cakupan {
    Semua,
    Dicentang,
    Kelompok(String),
    Rombel(String),
}

impl Cakupan {
    fn cocok(&self, s: &Siswa, terpilih: &HashSet<String>) -> bool {
        match self {
            Cakupan::Semua => true,
            Cakupan::Dicentang => terpilih.contains(&s.id()),
            Cakupan::Kelompok(k) => kelompok_dari_rombel(&s.rombel()) == *k,
            Cakupan::Rombel(r) => s.rombel().trim() == r,
        }
    }

    fn teks(&self) -> String {
        match self {
            Cakupan::Semua => "Semua anak".into(),
            Cakupan::Dicentang => "Anak yang dicentang".into(),
            Cakupan::Kelompok(k) => format!("{} (semua rombel)", nama_kelompok(k)),
            Cakupan::Rombel(r) => nama_rombel(r),
        }
    }
}

/// Kelompok (huruf awal rombel) beserta rombelnya apa adanya dari Excel, dengan jumlah anak.
fn daftar_rombel(data: &DataExcel) -> Vec<(String, usize, Vec<(String, usize)>)> {
    let mut m: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for s in &data.siswa {
        *m.entry(kelompok_dari_rombel(&s.rombel())).or_default().entry(s.rombel().trim().to_string()).or_default() += 1;
    }
    m.into_iter().map(|(k, r)| (k, r.values().sum(), r.into_iter().collect())).collect()
}

/// "2026-12-19 19:40:12" -> "19 Desember 2026, 19.40".
fn waktu_indonesia(w: &str) -> String {
    const BULAN: [&str; 12] = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
    match chrono::NaiveDateTime::parse_from_str(w, "%Y-%m-%d %H:%M:%S") {
        Ok(t) => {
            use chrono::{Datelike, Timelike};
            format!("{} {} {}, {:02}.{:02}", t.day(), BULAN[t.month0() as usize], t.year(), t.hour(), t.minute())
        }
        Err(_) => w.to_string(),
    }
}

fn nama_rombel(r: &str) -> String {
    if r.trim().is_empty() { "Tanpa rombel".into() } else { format!("Rombel {}", r.trim()) }
}

/// Daftar turun untuk memilih cakupan: semua, kelompok, atau rombel. Mengembalikan true bila berubah.
fn pilih_cakupan(
    ui: &mut egui::Ui,
    id_salt: &str,
    nilai: &mut Cakupan,
    data: &DataExcel,
    terpilih: &HashSet<String>,
    dengan_centang: bool,
    lebar: f32,
) -> bool {
    let jumlah = data.siswa.iter().filter(|s| nilai.cocok(s, terpilih)).count();
    let mut berubah = false;
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(sedang(format!("{}  ({jumlah})", nilai.teks()), 13.0))
        .width(lebar)
        .height(460.0)
        .show_ui(ui, |ui| {
            let mut opsi = |ui: &mut egui::Ui, v: Cakupan, label: egui::RichText| {
                if ui.selectable_label(*nilai == v, label).clicked() && *nilai != v {
                    *nilai = v;
                    berubah = true;
                }
            };
            opsi(ui, Cakupan::Semua, sedang(format!("Semua anak  ({})", data.siswa.len()), 13.0));
            if dengan_centang {
                opsi(ui, Cakupan::Dicentang, sedang(format!("Anak yang dicentang  ({})", terpilih.len()), 13.0));
            }
            for (k, n, rombel) in daftar_rombel(data) {
                ui.separator();
                opsi(ui, Cakupan::Kelompok(k.clone()), semi(format!("{}  ({n})", nama_kelompok(&k)), 13.0));
                for (r, j) in rombel {
                    opsi(ui, Cakupan::Rombel(r.clone()), teks(format!("      {}  ({j})", nama_rombel(&r)), 13.0));
                }
            }
        });
    berubah
}

/// Aksi yang dikumpulkan selama menggambar, lalu dijalankan sesudahnya.
#[derive(Clone, Copy)]
enum Aksi {
    Ke(Halaman),
    Atur(TabPengaturan),
    PilihFile,
    CocokkanKolom,
    ImporFoto,
    SimpanExcel,
    PratinjauAnak(usize),
    GantiFolder,
    BukaFolder,
    Buat,
    BukaCetak,
}

struct Toast {
    teks: String,
    nada: Nada,
    sampai: f64,
}

/// Pratinjau cetak yang sudah dibaca (disimpan supaya tidak dibaca ulang tiap gambar).
struct CachePratinjau {
    kunci: u64,
    dokumen: Result<Dokumen, String>,
}

pub struct AppBukuInduk {
    simpan: Tersimpan,
    data: Option<DataExcel>,
    galat_excel: Option<String>,
    halaman: Halaman,
    terpilih: HashSet<String>,
    cari: String,
    filter_data: Cakupan,
    /// Cakupan anak untuk pratinjau dan cetak (dipakai bersama).
    cakupan: Cakupan,
    filter_lengkap: FilterLengkap,
    aktif: Option<String>,
    tab_detail: TabDetail,
    tab_pengaturan: TabPengaturan,
    hasil: Option<Result<HasilCetak, String>>,
    pesan_pengaturan: Option<(bool, String)>,
    konfirmasi_hapus: bool,
    toast: Vec<Toast>,
    template_cache: Option<(String, Result<Vec<u8>, String>)>,
    pratinjau: Option<CachePratinjau>,
    pratinjau_id: Option<String>,
    cari_pratinjau: String,
    zoom: u32,
    gulir_hasil: bool,
    ctx: egui::Context,
    dialog_cetak: bool,
    cetak_dlg: dialog_cetak::KeadaanCetak,
    pembuka: pembuka::Pembuka,
    /// Jumlah isian kosong per anak, disimpan agar tidak dihitung ulang setiap frame.
    cache_kosong: std::cell::RefCell<Option<(u64, std::rc::Rc<Vec<usize>>)>>,
    pembaruan: Pembaruan,
    /// Jendela "Cocokkan kolom" (isinya pencocokan yang sedang diubah).
    dialog_kolom: Option<BTreeMap<String, String>>,
    kode_cache: Option<(String, std::collections::BTreeSet<String>)>,
    /// Impor foto dari folder yang sedang berjalan di latar belakang.
    impor_foto: Option<std::sync::mpsc::Receiver<(usize, Vec<String>, Vec<String>)>>,
    /// Cadangan yang sudah dibaca dan menunggu konfirmasi untuk dipulihkan.
    pulihkan: Option<crate::cadangan::IsiCadangan>,
    /// Jendela konfirmasi simpan ke Excel: teks yang sudah diketik pengguna.
    konfirmasi_excel: Option<String>,
    /// Riwayat perubahan yang sudah dibaca dari file (dibaca ulang setelah berubah).
    riwayat_cache: Option<Vec<crate::riwayat::Catatan>>,
    cari_riwayat: String,
}

// ---------------------------------------------------------------------------
// Data & logika
// ---------------------------------------------------------------------------

impl AppBukuInduk {
    pub fn new(cc: &eframe::CreationContext<'_>, file_awal: Option<PathBuf>) -> Self {
        atur_gaya(&cc.egui_ctx);
        let simpan: Tersimpan = cc.storage.and_then(|s| eframe::get_value(s, KUNCI_SIMPAN)).unwrap_or_default();
        let mut app = Self {
            simpan,
            data: None,
            galat_excel: None,
            halaman: Halaman::Beranda,
            terpilih: HashSet::new(),
            cari: String::new(),
            filter_data: Cakupan::Semua,
            cakupan: Cakupan::Semua,
            filter_lengkap: FilterLengkap::Semua,
            aktif: None,
            tab_detail: TabDetail::Lengkapi,
            tab_pengaturan: TabPengaturan::TahunAjaran,
            hasil: None,
            pesan_pengaturan: None,
            konfirmasi_hapus: false,
            toast: Vec::new(),
            template_cache: None,
            pratinjau: None,
            pratinjau_id: None,
            cari_pratinjau: String::new(),
            zoom: 0,
            gulir_hasil: false,
            ctx: cc.egui_ctx.clone(),
            dialog_cetak: false,
            cetak_dlg: Default::default(),
            pembuka: Default::default(),
            cache_kosong: Default::default(),
            pembaruan: Pembaruan::default(),
            dialog_kolom: None,
            kode_cache: None,
            impor_foto: None,
            pulihkan: None,
            konfirmasi_excel: None,
            riwayat_cache: None,
            cari_riwayat: String::new(),
        };
        // Buka lagi file Excel terakhir agar tidak perlu memilih ulang.
        let terakhir = app.simpan.file_excel.clone();
        if let Some(f) = file_awal {
            app.muat_excel(f);
        } else if !terakhir.is_empty() && Path::new(&terakhir).exists() {
            app.muat_excel(PathBuf::from(terakhir));
        }
        pembaruan::bersihkan();
        if app.simpan.pengaturan.cek_pembaruan && pembaruan::repo_siap() {
            app.pembaruan.periksa(&cc.egui_ctx, true);
        }
        app
    }

    fn muat_excel(&mut self, path: PathBuf) {
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        self.hasil = None;
        match baca_excel(&path) {
            Ok(mut d) => {
                terapkan_peta(&mut d, &self.simpan.pengaturan.peta_kolom);
                crate::excel::terapkan_ubahan_excel(&mut d, &self.simpan.ubahan_excel);
                self.terpilih = d.siswa.iter().map(|s| s.id()).collect();
                self.aktif = d.siswa.first().map(|s| s.id());
                self.pratinjau_id = None;
                self.filter_data = Cakupan::Semua;
                self.cakupan = Cakupan::Semua;
                self.cari.clear();
                self.galat_excel = None;
                self.simpan.file_excel = path.to_string_lossy().to_string();
                if self.simpan.pengaturan.folder_hasil.trim().is_empty() {
                    if let Some(dir) = path.parent() {
                        self.simpan.pengaturan.folder_hasil = dir.join("Hasil Buku Induk").to_string_lossy().to_string();
                    }
                }
                self.toast_baru(format!("Data {} anak berhasil dibaca", d.siswa.len()), Nada::Sukses);
                self.data = Some(d);
            }
            Err(e) => self.galat_excel = Some(e),
        }
    }

    fn pilih_file_excel(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Pilih file Excel Daftar Peserta Didik")
            .add_filter("File Excel", &["xlsx", "xls", "xlsm", "ods"])
            .pick_file()
        {
            self.muat_excel(p);
        }
    }

    fn toast_baru(&mut self, teks_t: impl Into<String>, nada: Nada) {
        // sampai = 0 berarti dihitung saat pertama kali tampil.
        self.toast.push(Toast { teks: teks_t.into(), nada, sampai: 0.0 });
    }

    fn tangani_drop(&mut self, ctx: &egui::Context) {
        let jatuh: Vec<PathBuf> = ctx
            .input(|i| i.raw.dropped_files.clone())
            .into_iter()
            .map(|f| f.path().to_path_buf())
            .filter(|p| !p.as_os_str().is_empty())
            .collect();
        let Some(path) = jatuh.first().cloned() else { return };
        // Folder → impor foto; satu foto → foto anak yang sedang dibuka; selain itu → file Excel.
        if self.data.is_some() && path.is_dir() {
            self.impor_folder_foto(path);
        } else if self.data.is_some() && crate::foto::gambar_didukung(&path) {
            match (&self.aktif, jatuh.len(), self.halaman) {
                (Some(id), 1, Halaman::DataAnak) => {
                    let id = id.clone();
                    self.pasang_foto(&id, &path);
                }
                _ => self.toast_baru("Untuk satu foto: buka Data Anak, pilih anaknya, lalu seret fotonya. Untuk banyak foto: seret foldernya.", Nada::Info),
            }
        } else {
            self.muat_excel(path);
            self.halaman = Halaman::Beranda;
        }
    }

    fn nama_sekolah(&self) -> String {
        let p = &self.simpan.pengaturan;
        if !p.nama_sekolah.trim().is_empty() {
            return p.nama_sekolah.clone();
        }
        self.data.as_ref().map(|d| d.sekolah.clone()).unwrap_or_default()
    }

    /// Anak yang masuk cakupan pratinjau/cetak, urut seperti di Excel.
    fn daftar_cetak(&self) -> Vec<String> {
        let Some(d) = self.data.as_ref() else { return Vec::new() };
        let p = &self.simpan.pengaturan;
        let mut siswa: Vec<&Siswa> = d.siswa.iter().filter(|s| self.cakupan.cocok(s, &self.terpilih)).collect();
        // Sama dengan urutan saat dicetak: per kelompok/rombel, lalu abjad nama.
        crate::isian::urutkan_cetak(&mut siswa, p, tahun_dasar(p, Some(d)));
        siswa.iter().map(|s| s.id()).collect()
    }

    /// Pasang satu foto untuk anak `id`.
    fn pasang_foto(&mut self, id: &str, file: &Path) {
        match crate::foto::simpan(id, file) {
            Ok(()) => self.toast_baru("Foto dipasang", Nada::Sukses),
            Err(e) => self.toast_baru(e, Nada::Bahaya),
        }
    }

    fn pilih_foto(&mut self, id: &str) {
        if let Some(f) = rfd::FileDialog::new()
            .set_title("Pilih pas foto anak")
            .add_filter("Foto", crate::foto::EKSTENSI)
            .pick_file()
        {
            self.pasang_foto(id, &f);
        }
    }

    fn pilih_folder_foto(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Pilih folder berisi foto anak").pick_folder() {
            self.impor_folder_foto(dir);
        }
    }

    /// Cocokkan & pasang semua foto di folder (di latar belakang supaya aplikasi tidak macet).
    fn impor_folder_foto(&mut self, dir: PathBuf) {
        let Some(data) = self.data.clone() else { return };
        if self.impor_foto.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.impor_foto = Some(rx);
        self.toast_baru("Memasang foto…", Nada::Info);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let h = crate::foto::cocokkan_folder(&dir, &data);
            let mut ok = 0;
            let mut gagal = Vec::new();
            for (id, f) in &h.cocok {
                match crate::foto::simpan(id, f) {
                    Ok(()) => ok += 1,
                    Err(e) => gagal.push(e),
                }
            }
            let _ = tx.send((ok, h.tidak_cocok, gagal));
            ctx.request_repaint();
        });
    }

    fn periksa_impor_foto(&mut self) {
        let Some(rx) = &self.impor_foto else { return };
        let Ok((ok, tidak_cocok, gagal)) = rx.try_recv() else { return };
        self.impor_foto = None;
        self.pratinjau = None;
        let mut t = format!("{ok} foto dipasang");
        if !tidak_cocok.is_empty() {
            let contoh: Vec<&str> = tidak_cocok.iter().take(3).map(String::as_str).collect();
            t.push_str(&format!(
                " · {} file tidak cocok dengan anak mana pun ({}{})",
                tidak_cocok.len(),
                contoh.join(", "),
                if tidak_cocok.len() > 3 { ", …" } else { "" }
            ));
        }
        if !gagal.is_empty() {
            t.push_str(&format!(" · {} gagal dibaca", gagal.len()));
        }
        self.toast_baru(t, if ok > 0 { Nada::Sukses } else { Nada::Peringatan });
    }

    /// Baca ulang file Excel (mis. setelah kolom dicocokkan), pilihan anak tetap.
    fn muat_ulang_excel(&mut self) {
        if self.baca_ulang_excel() {
            self.toast_baru("Kolom dicocokkan, data dibaca ulang", Nada::Sukses);
        }
    }

    /// Baca ulang file Excel yang sama tanpa mengubah pilihan. true jika berhasil.
    fn baca_ulang_excel(&mut self) -> bool {
        let path = PathBuf::from(&self.simpan.file_excel);
        match baca_excel(&path) {
            Ok(mut d) => {
                terapkan_peta(&mut d, &self.simpan.pengaturan.peta_kolom);
                crate::excel::terapkan_ubahan_excel(&mut d, &self.simpan.ubahan_excel);
                let ada: HashSet<String> = d.siswa.iter().map(|s| s.id()).collect();
                self.terpilih.retain(|id| ada.contains(id));
                self.data = Some(d);
                self.pratinjau = None;
                true
            }
            Err(e) => {
                self.toast_baru(format!("File Excel tidak bisa dibaca ulang: {e}"), Nada::Bahaya);
                false
            }
        }
    }

    /// Pastikan isi bentuk lembar sudah dibaca; kembalikan kuncinya (berubah jika lembar diganti).
    fn pastikan_template(&mut self) -> String {
        let p = &self.simpan.pengaturan;
        let waktu = if p.pakai_template_sendiri {
            std::fs::metadata(&p.template_sendiri).and_then(|m| m.modified()).ok()
        } else {
            None
        };
        let kunci_t = format!("{:?}|{}|{}|{waktu:?}", p.kertas, p.pakai_template_sendiri, p.template_sendiri);
        if self.template_cache.as_ref().map(|(k, _)| *k != kunci_t).unwrap_or(true) {
            self.template_cache = Some((kunci_t.clone(), baca_template(p)));
        }
        kunci_t
    }

    /// Kode isian yang tercetak di bentuk lembar yang sedang dipakai.
    fn kode_lembar(&mut self) -> std::collections::BTreeSet<String> {
        let k = self.pastikan_template();
        if self.kode_cache.as_ref().map(|(x, _)| *x != k).unwrap_or(true) {
            let kode = match &self.template_cache {
                Some((_, Ok(t))) => kode_di_template(t).unwrap_or_default(),
                _ => Default::default(),
            };
            self.kode_cache = Some((k, kode));
        }
        self.kode_cache.as_ref().map(|(_, k)| k.clone()).unwrap_or_default()
    }

    /// Siapkan pratinjau cetak untuk anak `id` (dibaca ulang hanya jika datanya berubah).
    fn siapkan_pratinjau(&mut self, id: &str) {
        use std::hash::{Hash, Hasher};
        let kunci_t = self.pastikan_template();
        let Some(data) = &self.data else { return };
        let Some(s) = data.siswa.iter().find(|s| s.id() == id) else { return };
        let p = &self.simpan.pengaturan;
        let dasar = tahun_dasar(p, Some(data));
        let nilai = isian_akhir(s, p, data, dasar, &self.simpan.ubahan);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        kunci_t.hash(&mut h);
        nilai.hash(&mut h);
        let kunci = h.finish();
        if self.pratinjau.as_ref().map(|c| c.kunci == kunci).unwrap_or(false) {
            return;
        }
        let dokumen = match &self.template_cache.as_ref().unwrap().1 {
            Ok(t) => pratinjau::baca(t, &nilai),
            Err(e) => Err(e.clone()),
        };
        self.pratinjau = Some(CachePratinjau { kunci, dokumen });
    }

    fn jalankan(&mut self, aksi: Option<Aksi>) {
        let Some(aksi) = aksi else { return };
        match aksi {
            Aksi::Ke(h) => self.halaman = h,
            Aksi::Atur(t) => {
                self.tab_pengaturan = t;
                self.halaman = Halaman::Pengaturan;
            }
            Aksi::PilihFile => self.pilih_file_excel(),
            Aksi::ImporFoto => self.pilih_folder_foto(),
            Aksi::SimpanExcel => self.konfirmasi_excel = Some(String::new()),
            Aksi::CocokkanKolom => self.dialog_kolom = Some(self.simpan.pengaturan.peta_kolom.clone()),
            Aksi::PratinjauAnak(i) => {
                if let Some(s) = self.data.as_ref().and_then(|d| d.siswa.get(i)) {
                    self.pratinjau_id = Some(s.id());
                }
                self.halaman = Halaman::Pratinjau;
            }
            Aksi::GantiFolder => {
                if let Some(f) = rfd::FileDialog::new().set_title("Pilih folder untuk menyimpan hasil").pick_folder() {
                    self.simpan.pengaturan.folder_hasil = f.to_string_lossy().to_string();
                }
            }
            Aksi::BukaFolder => {
                let f = PathBuf::from(&self.simpan.pengaturan.folder_hasil);
                let _ = std::fs::create_dir_all(&f);
                let _ = open::that_detached(f);
            }
            Aksi::Buat => self.buat_dokumen(),
            Aksi::BukaCetak => self.buka_dialog_cetak(),
        }
    }

    fn buat_dokumen(&mut self) {
        let ids: HashSet<String> = self.daftar_cetak().into_iter().collect();
        let Some(data) = &self.data else { return };
        let folder = PathBuf::from(&self.simpan.pengaturan.folder_hasil);
        let hasil = cetak(data, &self.simpan.pengaturan, &self.simpan.ubahan, &ids, &folder);
        match &hasil {
            Ok(h) => self.toast_baru(format!("{} file Word berhasil dibuat", h.file.len()), Nada::Sukses),
            Err(_) => self.toast_baru("Gagal membuat dokumen", Nada::Bahaya),
        }
        self.hasil = Some(hasil);
        self.gulir_hasil = true;
    }
}

const JUMLAH_ISIAN_WAJIB: usize = 8;

/// Jumlah isian manual (yang biasanya tidak ada di Excel) yang masih kosong.
/// Sidik jari semua masukan `jumlah_kosong`: berubah bila data, pengaturan, atau isian berubah.
fn kunci_kosong(data: &DataExcel, p: &Pengaturan, dasar: i32, ubahan: &HashMap<String, BTreeMap<String, String>>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dasar.hash(&mut h);
    format!("{p:?}").hash(&mut h);
    data.siswa.len().hash(&mut h);
    for s in &data.siswa {
        let mut isi: Vec<_> = s.kolom.iter().collect();
        isi.sort_unstable();
        isi.hash(&mut h);
    }
    let mut u: Vec<_> = ubahan.iter().collect();
    u.sort_unstable_by(|a, b| a.0.cmp(b.0));
    u.hash(&mut h);
    h.finish()
}

impl AppBukuInduk {
    /// Jumlah isian kosong untuk setiap anak (urut seperti `data.siswa`), dari cache bila masukan tidak berubah.
    fn kosong_semua(&self, data: &DataExcel, p: &Pengaturan, dasar: i32) -> std::rc::Rc<Vec<usize>> {
        let kunci = kunci_kosong(data, p, dasar, &self.simpan.ubahan);
        if let Some((k, v)) = &*self.cache_kosong.borrow()
            && *k == kunci
        {
            return v.clone();
        }
        let v = std::rc::Rc::new(data.siswa.iter().map(|s| jumlah_kosong(s, p, data, dasar, &self.simpan.ubahan)).collect::<Vec<_>>());
        *self.cache_kosong.borrow_mut() = Some((kunci, v.clone()));
        v
    }
}

fn jumlah_kosong(
    s: &Siswa,
    p: &Pengaturan,
    data: &DataExcel,
    dasar: i32,
    ubahan: &HashMap<String, BTreeMap<String, String>>,
) -> usize {
    let h = hitung_isian(s, p, data, dasar);
    let u = ubahan.get(&s.id());
    ISIAN_MANUAL
        .iter()
        .filter(|m| m.kode != "asal_tk")
        .filter(|m| {
            let v = u.and_then(|u| u.get(m.kode)).or_else(|| h.get(m.kode));
            v.map(|v| v.trim().is_empty()).unwrap_or(true)
        })
        .count()
}

fn nama_kelompok(k: &str) -> String {
    if k.is_empty() { "Tanpa kelompok".into() } else { format!("Kelompok {k}") }
}

/// Ringkasan (kelompok, tahun ajaran) -> jumlah anak.
fn ringkas_kelompok<'a>(
    siswa: impl Iterator<Item = &'a Siswa>,
    p: &Pengaturan,
    dasar: i32,
) -> BTreeMap<(String, i32), usize> {
    let mut m = BTreeMap::new();
    for s in siswa {
        *m.entry((kelompok_dari_rombel(&s.rombel()), tahun_siswa(p, dasar, s))).or_default() += 1;
    }
    m
}

/// Bulatan anak di daftar: pas foto jika ada, selain itu inisial nama.
fn cat_avatar_foto(pt: &egui::Painter, pusat: Pos2, ukuran: f32, s: &Siswa, warna: Color32, latar: Color32) {
    if let Some(t) = crate::foto::berkas(&s.id()).and_then(|f| crate::foto::tekstur(pt.ctx(), &f, true)) {
        // Ambil bagian atas foto 3:4 yang persegi (wajah), lalu digambar bulat.
        let r = Rect::from_center_size(pusat, Vec2::splat(ukuran));
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.08), Pos2::new(1.0, 0.83));
        pt.add(egui::epaint::RectShape::filled(r, ukuran / 2.0, Color32::WHITE).with_texture(t.id(), uv));
        return;
    }
    cat_avatar(pt, pusat, ukuran, &s.nama(), warna, latar);
}

fn teks_potong(painter: &egui::Painter, t: &str, font: egui::FontId, warna: Color32, lebar: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::single_section(t.to_string(), egui::TextFormat::simple(font, warna));
    job.wrap = egui::text::TextWrapping::truncate_at_width(lebar.max(10.0));
    painter.layout_job(job)
}

/// Dua kolom berdampingan dengan perbandingan lebar `rasio` untuk kolom kiri.
fn dua_kolom(ui: &mut egui::Ui, rasio: f32, kiri: impl FnOnce(&mut egui::Ui), kanan: impl FnOnce(&mut egui::Ui)) {
    let jarak = 20.0;
    let w = ui.available_width();
    let wk = ((w - jarak) * rasio).floor();
    let wn = w - jarak - wk;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = jarak;
        ui.allocate_ui_with_layout(Vec2::new(wk, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(wk);
            kiri(ui)
        });
        ui.allocate_ui_with_layout(Vec2::new(wn, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(wn);
            kanan(ui)
        });
    });
}

/// Tombol selebar tempat.
fn tombol_lebar(ui: &mut egui::Ui, jenis: JenisTombol, ikon_nama: &str, teks_t: &str) -> egui::Response {
    let (isi, latar, garis) = match jenis {
        JenisTombol::Utama => (Color32::WHITE, PRIMER, PRIMER),
        JenisTombol::Sukses => (Color32::WHITE, SUKSES, SUKSES),
        _ => (TEKS_SEDANG, KARTU, GARIS_TEGAS),
    };
    ui.add(
        egui::Button::image_and_text(gambar_ikon(ikon_nama, isi, 19.0), sedang(teks_t, 14.5).color(isi))
            .fill(latar)
            .stroke(Stroke::new(1.0, garis))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(ui.available_width(), 44.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kotak pilihan bergaya radio (judul + keterangan). Mengembalikan true bila diklik.
fn pilihan_radio(ui: &mut egui::Ui, dipilih: bool, ikon_nama: &str, judul: &str, ket: &str, tanda: Option<&str>) -> bool {
    let r = egui::Frame::default()
        .fill(if dipilih { PRIMER_MUDA } else { KARTU })
        .stroke(Stroke::new(1.0, if dipilih { PRIMER_GARIS } else { GARIS }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (lingkar, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                if dipilih {
                    ui.painter().circle_filled(lingkar.center(), 9.0, PRIMER);
                    ui.painter().circle_filled(lingkar.center(), 3.5, Color32::WHITE);
                } else {
                    ui.painter().circle(lingkar.center(), 8.25, KARTU, Stroke::new(1.5, GARIS_TEGAS));
                }
                ui.add_space(4.0);
                ikon_kotak(ui, ikon_nama, if dipilih { PRIMER } else { TEKS_LEMBUT }, if dipilih { KARTU } else { GARIS_LEMBUT }, 36.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(semi(judul, 14.0));
                    ui.add(egui::Label::new(lembut(ket)).wrap());
                });
                if let Some(t) = tanda {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        lencana(ui, t, SUKSES, SUKSES_MUDA);
                    });
                }
            });
        })
        .response;
    let klik = ui.interact(r.rect, ui.scope_id().with(("radio", judul)), Sense::click());
    klik.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Kotak pencarian bergaya.
fn kotak_cari(ui: &mut egui::Ui, nilai: &mut String, petunjuk: &str, lebar: f32) {
    egui::Frame::default()
        .fill(KARTU)
        .stroke(Stroke::new(1.0, GARIS_TEGAS))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 2))
        .show(ui, |ui| {
            ui.set_width(lebar);
            ui.horizontal(|ui| {
                ikon(ui, "magnifer", TEKS_PUDAR, 16.0);
                ui.add(
                    TextEdit::singleline(nilai)
                        .hint_text(petunjuk)
                        .frame(egui::Frame::NONE)
                        .desired_width(ui.available_width() - 4.0)
                        .margin(Margin::symmetric(0, 7)),
                );
            });
        });
}

fn isian_teks(ui: &mut egui::Ui, nilai: &mut String, petunjuk: &str) -> egui::Response {
    ui.add(TextEdit::singleline(nilai).hint_text(petunjuk).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)))
}

// ---------------------------------------------------------------------------
// Kerangka utama
// ---------------------------------------------------------------------------

impl eframe::App for AppBukuInduk {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, KUNCI_SIMPAN, &self.simpan);
    }

    /// Simpan otomatis lebih sering (bawaan 30 detik), supaya isian & perubahan tidak hilang
    /// jika komputer mati mendadak.
    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(5)
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tangani_drop(&ctx);
        if self.data.is_none() && matches!(self.halaman, Halaman::DataAnak | Halaman::Pratinjau | Halaman::Cetak) {
            self.halaman = Halaman::Beranda;
        }

        egui::Panel::left("sidebar")
            .resizable(false)
            .default_size(LEBAR_SIDEBAR)
            .min_size(LEBAR_SIDEBAR)
            .max_size(LEBAR_SIDEBAR)
            .frame(egui::Frame::default().fill(KARTU).stroke(Stroke::new(1.0, GARIS)).inner_margin(Margin::symmetric(14, 18)))
            .show(ui, |ui| self.ui_sidebar(ui));

        egui::Panel::top("bilah")
            .frame(
                egui::Frame::default()
                    .fill(KARTU)
                    .stroke(Stroke::new(1.0, GARIS))
                    .inner_margin(Margin { left: 28, right: 24, top: 14, bottom: 14 }),
            )
            .show(ui, |ui| self.ui_bilah(ui));

        // Data Anak & Pratinjau punya panel sendiri (detail / daftar anak), jadi mengatur panel tengahnya sendiri.
        match self.halaman {
            Halaman::DataAnak => self.ui_data_anak(ui),
            Halaman::Pratinjau => self.ui_pratinjau(ui),
            h => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::default().fill(LATAR).inner_margin(Margin::same(0)))
                    .show(ui, |ui| match h {
                        Halaman::Beranda => self.ui_beranda(ui),
                        Halaman::Cetak => self.ui_cetak(ui),
                        Halaman::Pengaturan => self.ui_pengaturan(ui),
                        Halaman::Riwayat => self.ui_riwayat(ui),
                        _ => self.ui_bantuan(ui),
                    });
            }
        }

        self.ui_seret(&ctx);
        self.pembaruan.perbarui(&ctx);
        self.ui_dialog_cetak(&ctx);
        self.ui_dialog_kolom(&ctx);
        self.periksa_impor_foto();
        self.ui_dialog_pulihkan(&ctx);
        self.ui_dialog_simpan_excel(&ctx);
        // Hasil cetak yang dikirim di latar (Windows): beri tahu bila gagal.
        for r in printer::ambil_laporan() {
            if let Err(e) = r {
                self.toast_baru(e, Nada::Bahaya);
            }
        }
        self.ui_toast(&ctx);
        self.ui_pembuka(&ctx);
    }
}

impl AppBukuInduk {
    // ------------------------------------------------------------ Sidebar
    fn ui_sidebar(&mut self, ui: &mut egui::Ui) {
        let mut aksi = None;
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            // Selama animasi pembuka, logo digambar oleh animasi yang meluncur ke sini.
            let tampil = self.pembuka.selesai;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            self.pembuka.sasaran_logo = Some(r);
            if tampil {
                pembuka::cat_logo(ui, r, 1.0);
            }
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(tebal("CLIRA", 16.0));
                ui.label(lembut("Buku Induk Anak Didik").size(12.0));
            });
        });
        ui.add_space(26.0);

        let ada = self.data.is_some();
        let n_terpilih = self.data.as_ref().map(|d| d.siswa.len()).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(label_bagian("Menu utama"));
        });
        ui.add_space(2.0);
        for (h, ik, label, lencana_t, butuh_data) in [
            (Halaman::Beranda, "widget-5", "Beranda", String::new(), false),
            (Halaman::DataAnak, "users-group-two-rounded", "Data Anak", if ada { n_terpilih.to_string() } else { String::new() }, true),
            (Halaman::Pratinjau, "eye", "Pratinjau", String::new(), true),
            (Halaman::Cetak, "printer-minimalistic", "Cetak", String::new(), true),
        ] {
            if self.item_menu(ui, h, ik, label, &lencana_t, !butuh_data || ada) {
                aksi = Some(Aksi::Ke(h));
            }
        }
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(label_bagian("Lainnya"));
        });
        ui.add_space(2.0);
        for (h, ik, label) in [
            (Halaman::Pengaturan, "settings-minimalistic", "Pengaturan"),
            (Halaman::Riwayat, "history", "Riwayat Perubahan"),
            (Halaman::Bantuan, "question-circle", "Bantuan"),
        ] {
            if self.item_menu(ui, h, ik, label, "", true) {
                aksi = Some(Aksi::Ke(h));
            }
        }

        // Bagian bawah: data sekolah & catatan privasi.
        // Didorong ke bawah memakai tinggi yang diukur pada gambar sebelumnya.
        let id_tinggi = ui.scope_id().with("tinggi_bawah");
        let tinggi = ui.data(|d| d.get_temp::<f32>(id_tinggi)).unwrap_or(150.0);
        ui.add_space((ui.available_height() - tinggi).max(12.0));
        let mulai = ui.cursor().top();
        if let Some(r) = self.pembaruan.rilis_baru() {
            let siap = matches!(self.pembaruan.keadaan, Keadaan::Siap(..));
            let mengunduh = matches!(self.pembaruan.keadaan, Keadaan::Mengunduh(_));
            let kemajuan = self.pembaruan.kemajuan();
            let versi = r.versi.to_string();
            egui::Frame::default()
                .fill(PRIMER_MUDA)
                .stroke(Stroke::new(1.0, PRIMER_GARIS))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.horizontal(|ui| {
                        ikon(ui, "download-minimalistic", PRIMER, 16.0);
                        ui.label(semi(if siap { "Pembaruan siap dipasang".to_string() } else { format!("Versi {versi} tersedia") }, 13.0).color(PRIMER));
                    });
                    if mengunduh {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                        cat_kemajuan(ui.painter(), rect, kemajuan, PRIMER);
                        ui.label(lembut(format!("Mengunduh… {:.0}%", kemajuan * 100.0)).size(12.0));
                    } else if tautan(ui, if siap { "restart" } else { "alt-arrow-right" }, if siap { "Mulai ulang & pasang" } else { "Lihat & perbarui" }).clicked() {
                        aksi = Some(Aksi::Atur(TabPengaturan::Pembaruan));
                    }
                });
            ui.add_space(8.0);
        }
        {
            egui::Frame::default()
                .fill(PERMUKAAN)
                .stroke(Stroke::new(1.0, GARIS))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        match &self.data {
                            Some(d) => {
                                let p = &self.simpan.pengaturan;
                                let dasar = tahun_dasar(p, Some(d));
                                ui.horizontal(|ui| {
                                    ikon(ui, "buildings", PRIMER, 16.0);
                                    ui.add(egui::Label::new(semi(self.nama_sekolah(), 13.0)).truncate());
                                });
                                ui.label(lembut(format!("TA {}  ·  {} anak", teks_tahun_ajaran(dasar), d.siswa.len())).size(12.0));
                                ui.horizontal(|ui| {
                                    ikon(ui, "file-text", TEKS_PUDAR, 14.0);
                                    ui.add(egui::Label::new(lembut(&d.nama_file).size(11.5)).truncate()).on_hover_text(&d.nama_file);
                                });
                                if tautan(ui, "restart", "Ganti file Excel").clicked() {
                                    aksi = Some(Aksi::PilihFile);
                                }
                            }
                            None => {
                                ui.label(semi("Belum ada data", 13.0));
                                ui.label(lembut("Masukkan file Excel dari Dapodik untuk mulai.").size(12.0));
                                ui.add_space(2.0);
                                if tombol(ui, JenisTombol::Utama, "upload-minimalistic", "Pilih File Excel").clicked() {
                                    aksi = Some(Aksi::PilihFile);
                                }
                            }
                        }
                    });
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ikon(ui, "shield-check", SUKSES, 15.0);
                ui.label(lembut("Data tersimpan di komputer ini saja").size(11.5));
            });
        }
        let ukur = ui.cursor().top() - mulai;
        if (ukur - tinggi).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id_tinggi, ukur));
            ui.ctx().request_repaint();
        }
        self.jalankan(aksi);
    }

    fn item_menu(&self, ui: &mut egui::Ui, h: Halaman, ik: &str, label: &str, lencana_t: &str, aktif_ok: bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), if aktif_ok { Sense::click() } else { Sense::hover() });
        let dipilih = self.halaman == h;
        let p = ui.painter();
        if dipilih {
            p.rect_filled(rect, 8.0, PRIMER_MUDA);
        } else if resp.hovered() && aktif_ok {
            p.rect_filled(rect, 8.0, GARIS_LEMBUT);
        }
        let warna = if !aktif_ok {
            TEKS_PUDAR
        } else if dipilih {
            PRIMER
        } else {
            TEKS_SEDANG
        };
        let r_ikon = Rect::from_center_size(Pos2::new(rect.left() + 22.0, rect.center().y), Vec2::splat(20.0));
        if dipilih {
            gambar_ikon_tebal(ik, warna, 20.0).paint_at(ui, r_ikon);
        } else {
            gambar_ikon(ik, warna, 20.0).paint_at(ui, r_ikon);
        }
        p.text(
            Pos2::new(rect.left() + 42.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            huruf(if dipilih { FONT_SEMI } else { FONT_SEDANG }, 14.0),
            if dipilih { PRIMER } else if aktif_ok { TEKS } else { TEKS_PUDAR },
        );
        if !aktif_ok {
            gambar_ikon("lock-keyhole-minimalistic", TEKS_PUDAR, 15.0)
                .paint_at(ui, Rect::from_center_size(Pos2::new(rect.right() - 18.0, rect.center().y), Vec2::splat(15.0)));
        } else if !lencana_t.is_empty() {
            let g = p.layout_no_wrap(lencana_t.to_string(), huruf(FONT_SEMI, 11.5), if dipilih { PRIMER } else { TEKS_LEMBUT });
            let lr = Rect::from_min_size(
                Pos2::new(rect.right() - g.size().x - 22.0, rect.center().y - 10.0),
                Vec2::new(g.size().x + 14.0, 20.0),
            );
            p.rect_filled(lr, 10.0, if dipilih { KARTU } else { GARIS_LEMBUT });
            p.galley(lr.center() - g.size() / 2.0, g, TEKS);
        }
        let resp = if aktif_ok {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp.on_hover_text("Masukkan file Excel dulu di Beranda")
        };
        resp.clicked()
    }

    // ------------------------------------------------------------ Bilah atas
    fn ui_bilah(&mut self, ui: &mut egui::Ui) {
        let (judul, ket) = match self.halaman {
            Halaman::Beranda => ("Beranda", "Ringkasan data dan langkah membuat buku induk"),
            Halaman::DataAnak => ("Data Anak", "Centang anak yang akan dicetak, lalu lengkapi data yang tidak ada di Excel"),
            Halaman::Pratinjau => ("Pratinjau Cetak", "Periksa lembar buku induk setiap anak sebelum dicetak"),
            Halaman::Cetak => ("Cetak", "Cetak langsung ke printer, atau simpan sebagai PDF / file Word"),
            Halaman::Pengaturan => ("Pengaturan", "Tahun ajaran, data sekolah, dan bentuk lembar"),
            Halaman::Riwayat => ("Riwayat Perubahan", "Perubahan data yang sudah disimpan ke file Excel"),
            Halaman::Bantuan => ("Bantuan", "Panduan singkat memakai aplikasi"),
        };
        let mut aksi = None;
        let n = self.daftar_cetak().len();
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(tebal(judul, 19.0));
                ui.label(lembut(ket));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.halaman {
                Halaman::Beranda if self.data.is_some() => {
                    if tombol(ui, JenisTombol::Utama, "users-group-two-rounded", "Buka Data Anak").clicked() {
                        aksi = Some(Aksi::Ke(Halaman::DataAnak));
                    }
                    if tombol(ui, JenisTombol::Sekunder, "upload-minimalistic", "Ganti File Excel").clicked() {
                        aksi = Some(Aksi::PilihFile);
                    }
                }
                Halaman::DataAnak => {
                    if ui
                        .add_enabled_ui(n > 0, |ui| tombol(ui, JenisTombol::Utama, "printer-minimalistic", &format!("Lanjut ke Cetak ({n})")))
                        .inner
                        .clicked()
                    {
                        aksi = Some(Aksi::Ke(Halaman::Cetak));
                    }
                    if tombol(ui, JenisTombol::Sekunder, "eye", "Pratinjau").clicked() {
                        aksi = Some(Aksi::Ke(Halaman::Pratinjau));
                    }
                    let sibuk = self.impor_foto.is_some();
                    if ui
                        .add_enabled_ui(!sibuk, |ui| tombol(ui, JenisTombol::Sekunder, "user-id", if sibuk { "Memasang foto…" } else { "Impor Foto" }))
                        .inner
                        .on_hover_text("Pilih folder foto. Nama file: NISN, No. induk, NIK, atau nama anak.")
                        .clicked()
                    {
                        aksi = Some(Aksi::ImporFoto);
                    }
                    let n_ubah = self.jumlah_ubahan_excel();
                    if n_ubah > 0
                        && tombol(ui, JenisTombol::Sekunder, "file-check", &format!("Simpan ke Excel ({n_ubah})"))
                            .on_hover_text("Tulis perubahan dari tab Data Excel ke file Excel")
                            .clicked()
                    {
                        aksi = Some(Aksi::SimpanExcel);
                    }
                }
                Halaman::Pratinjau => {
                    if ui
                        .add_enabled_ui(n > 0, |ui| tombol(ui, JenisTombol::Utama, "printer-minimalistic", &format!("Cetak Sekarang ({n})")))
                        .inner
                        .clicked()
                    {
                        aksi = Some(Aksi::BukaCetak);
                    }
                }
                _ => {}
            });
        });
        self.jalankan(aksi);
    }

    // ------------------------------------------------------------ Beranda
    fn ui_beranda(&mut self, ui: &mut egui::Ui) {
        let aksi = Cell::new(None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::default().inner_margin(Margin::same(28)).show(ui, |ui| {
                if self.data.is_none() {
                    self.ui_beranda_kosong(ui, &aksi);
                    return;
                }
                let d = self.data.as_ref().unwrap();
                let p = &self.simpan.pengaturan;
                let dasar = tahun_dasar(p, Some(d));
                let grup = ringkas_kelompok(d.siswa.iter(), p, dasar);
                let belum = self.kosong_semua(d, p, dasar).iter().filter(|n| **n > 0).count();
                let n = d.siswa.len();

                ui.spacing_mut().item_spacing.x = 16.0;
                ui.columns(4, |c| {
                    kartu_angka(&mut c[0], "users-group-rounded", PRIMER, PRIMER_MUDA, "Jumlah anak", &n.to_string(), &{
                        let r = daftar_rombel(d);
                        format!("{} kelompok  ·  {} rombel", r.len(), r.iter().map(|x| x.2.len()).sum::<usize>())
                    });
                    let kel = grup.iter().map(|((k, _), j)| format!("{}: {j}", if k.is_empty() { "-" } else { k })).collect::<Vec<_>>().join("  ·  ");
                    kartu_angka(&mut c[1], "layers-minimalistic", INFO, INFO_MUDA, "Kelompok", &grup.len().to_string(), &kel);
                    kartu_angka(&mut c[2], "calendar-mark", TEAL_TUA, Color32::from_rgb(227, 239, 239), "Tahun ajaran", &teks_tahun_ajaran(dasar), if p.tahun_ajaran_otomatis { "otomatis dari tanggal unduh" } else { "diatur sendiri" });
                    let (w, l) = if belum > 0 { (PERINGATAN, PERINGATAN_MUDA) } else { (SUKSES, SUKSES_MUDA) };
                    kartu_angka(&mut c[3], "clipboard-list", w, l, "Perlu dilengkapi", &belum.to_string(), if belum > 0 { "anak dengan data belum lengkap" } else { "semua data sudah lengkap" });
                });
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(12.0);

                dua_kolom(
                    ui,
                    0.6,
                    |ui| {
                        kartu(ui, |ui| {
                            kepala_kartu(ui, "Kelompok & tahun ajaran", "Tahun ajaran yang ditulis di lembar setiap kelompok", |ui| {
                                if tautan(ui, "pen-2", "Ubah").clicked() {
                                    aksi.set(Some(Aksi::Atur(TabPengaturan::TahunAjaran)));
                                }
                            });
                            ui.add_space(10.0);
                            // Kepala tabel
                            let kolom = [0.0, 0.22, 0.5, 0.66, 0.83];
                            let rombel_k = daftar_rombel(d);
                            let baris = |ui: &mut egui::Ui, isi: [&str; 5], kepala: bool, warna: Option<(Color32, Color32)>| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if kepala { 30.0 } else { 44.0 }), Sense::hover());
                                let pt = ui.painter();
                                if kepala {
                                    pt.rect_filled(rect, 6.0, PERMUKAAN);
                                } else {
                                    pt.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - 1.0), Vec2::new(rect.width(), 1.0)), 0.0, GARIS_LEMBUT);
                                }
                                for (i, t) in isi.iter().enumerate() {
                                    let x = rect.left() + 12.0 + rect.width() * kolom[i];
                                    let pos = Pos2::new(x, rect.center().y);
                                    if kepala {
                                        pt.text(pos, Align2::LEFT_CENTER, t.to_uppercase(), huruf(FONT_SEMI, 11.0), TEKS_LEMBUT);
                                    } else if i == 0 {
                                        let (w, l) = warna.unwrap_or((TEKS_LEMBUT, GARIS_LEMBUT));
                                        pt.circle_filled(Pos2::new(x + 5.0, pos.y), 5.0, w);
                                        let _ = l;
                                        pt.text(Pos2::new(x + 18.0, pos.y), Align2::LEFT_CENTER, *t, huruf(FONT_SEMI, 13.5), TEKS);
                                    } else {
                                        // Potong teks yang terlalu panjang agar tidak menimpa kolom sebelahnya.
                                        let ujung = kolom.get(i + 1).map(|k| rect.left() + 12.0 + rect.width() * k - 10.0).unwrap_or(rect.right());
                                        let mut teks = t.to_string();
                                        let lebar = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), huruf(FONT_SEDANG, 13.0), TEKS_SEDANG).size().x);
                                        if x + lebar(&teks) > ujung {
                                            while !teks.is_empty() && x + lebar(&format!("{teks}…")) > ujung {
                                                teks.pop();
                                            }
                                            teks = format!("{}…", teks.trim_end_matches([',', ' ']));
                                        }
                                        pt.text(pos, Align2::LEFT_CENTER, teks, huruf(FONT_SEDANG, 13.0), TEKS_SEDANG);
                                    }
                                }
                            };
                            baris(ui, ["Kelompok", "Rombel", "Jumlah anak", "Tahun ajaran", "Diterima"], true, None);
                            for ((k, t), j) in &grup {
                                let diterima = if p.tanggal_diterima.trim().is_empty() {
                                    "-".to_string()
                                } else {
                                    format!("{} {}", p.tanggal_diterima.trim(), t)
                                };
                                let rombel = rombel_k
                                    .iter()
                                    .find(|x| x.0 == *k)
                                    .map(|x| x.2.iter().map(|(r, _)| if r.is_empty() { "-".to_string() } else { r.clone() }).collect::<Vec<_>>().join(", "))
                                    .unwrap_or_default();
                                baris(ui, [&nama_kelompok(k), &rombel, &format!("{j} anak"), &teks_tahun_ajaran(*t), &diterima], false, Some(warna_kelompok(k)));
                            }
                        });
                    },
                    |ui| {
                        kartu(ui, |ui| {
                            kepala_kartu(ui, "Sumber data", "File Excel dari Dapodik", |ui| {
                                if tautan(ui, "restart", "Ganti").clicked() {
                                    aksi.set(Some(Aksi::PilihFile));
                                }
                            });
                            ui.add_space(8.0);
                            let lebar = 96.0;
                            baris_info(ui, "File", &d.nama_file, lebar);
                            baris_info(ui, "Sekolah", &self.nama_sekolah(), lebar);
                            baris_info(ui, "Kecamatan", &d.kecamatan, lebar);
                            baris_info(ui, "Kabupaten", &d.kabupaten, lebar);
                            baris_info(ui, "Provinsi", &d.provinsi, lebar);
                            let tgl = d.tanggal_unduh.map(|t| tanggal_indonesia(&t.format("%Y-%m-%d").to_string())).unwrap_or_default();
                            baris_info(ui, "Diunduh", &tgl, lebar);
                            let hilang = kolom_hilang(d).len();
                            let ket = if hilang == 0 {
                                format!("{} kolom terbaca", d.kolom.len())
                            } else {
                                format!("{} kolom terbaca · {hilang} belum ditemukan", d.kolom.len())
                            };
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(Vec2::new(lebar, 22.0), Layout::left_to_right(Align::Center), |ui| {
                                    ui.set_min_width(lebar);
                                    ui.label(teks("Kolom", 13.0).color(TEKS_LEMBUT));
                                });
                                ui.label(sedang(ket, 13.0));
                            });
                            ui.add_space(4.0);
                            if tautan(ui, "tuning-2", "Cocokkan kolom").clicked() {
                                aksi.set(Some(Aksi::CocokkanKolom));
                            }
                        });
                    },
                );
                ui.add_space(12.0);

                kartu(ui, |ui| {
                    kepala_kartu(ui, "Langkah membuat buku induk", "Ikuti dari atas ke bawah", |_| {});
                    ui.add_space(8.0);
                    let langkah = [
                        (true, "Masukkan file Excel", format!("{} anak terbaca dari {}", n, d.nama_file), "", None),
                        (
                            belum == 0,
                            "Lengkapi data anak",
                            if belum == 0 { "Semua data tambahan sudah diisi".to_string() } else { format!("{belum} anak belum lengkap (golongan darah, imunisasi, dll). Boleh dikosongkan.") },
                            "Buka Data Anak",
                            Some(Aksi::Ke(Halaman::DataAnak)),
                        ),
                        (false, "Periksa pratinjau", "Lihat lembar setiap anak seperti saat dicetak".to_string(), "Buka Pratinjau", Some(Aksi::Ke(Halaman::Pratinjau))),
                        (false, "Cetak", "Cetak langsung ke printer, simpan PDF, atau file Word".to_string(), "Buka Cetak", Some(Aksi::Ke(Halaman::Cetak))),
                    ];
                    // Garis waktu: lingkaran langkah dihubungkan garis; langkah berikutnya disorot.
                    let saat_ini = langkah.iter().position(|l| !l.0);
                    let n_langkah = langkah.len();
                    let mut sebelumnya_selesai = true;
                    for (i, (selesai, judul, ket, tombol_t, a)) in langkah.into_iter().enumerate() {
                        let lebar = ui.available_width();
                        let (baris, _) = ui.allocate_exact_size(Vec2::new(lebar, 70.0), Sense::hover());
                        let pt = ui.painter();
                        let c = Pos2::new(baris.left() + 18.0, baris.center().y);
                        let warna_garis = |ok: bool| Stroke::new(2.0, if ok { SUKSES_GARIS } else { GARIS });
                        if i > 0 {
                            pt.line_segment([Pos2::new(c.x, baris.top()), Pos2::new(c.x, c.y - 18.0)], warna_garis(sebelumnya_selesai));
                        }
                        if i + 1 < n_langkah {
                            pt.line_segment([Pos2::new(c.x, c.y + 18.0), Pos2::new(c.x, baris.bottom())], warna_garis(selesai));
                        }
                        let sekarang = saat_ini == Some(i);
                        if selesai {
                            pt.circle_filled(c, 16.0, SUKSES);
                            let (p1, p2, p3) = (c + Vec2::new(-6.0, 0.5), c + Vec2::new(-1.5, 5.0), c + Vec2::new(6.5, -4.5));
                            pt.line_segment([p1, p2], Stroke::new(2.4, Color32::WHITE));
                            pt.line_segment([p2, p3], Stroke::new(2.4, Color32::WHITE));
                        } else if sekarang {
                            pt.circle_filled(c, 19.0, PRIMER_MUDA);
                            pt.circle_filled(c, 16.0, PRIMER);
                            pt.text(c, Align2::CENTER_CENTER, (i + 1).to_string(), huruf(FONT_SEMI, 13.5), Color32::WHITE);
                        } else {
                            pt.circle(c, 15.25, KARTU, Stroke::new(1.5, GARIS_TEGAS));
                            pt.text(c, Align2::CENTER_CENTER, (i + 1).to_string(), huruf(FONT_SEMI, 13.0), TEKS_LEMBUT);
                        }

                        let lebar_tombol = 168.0;
                        let x_teks = baris.left() + 52.0;
                        let lebar_teks = baris.right() - x_teks - if a.is_some() { lebar_tombol + 24.0 } else { 0.0 };
                        let warna_judul = if selesai { TEKS_SEDANG } else { TEKS };
                        let g = teks_potong(pt, judul, huruf(FONT_SEMI, 14.0), warna_judul, lebar_teks);
                        let lebar_judul = g.size().x;
                        pt.galley(Pos2::new(x_teks, c.y - 20.0), g, warna_judul);
                        if sekarang {
                            lencana_cat(pt, Pos2::new(x_teks + lebar_judul + 10.0, c.y - 11.0), "Berikutnya", PRIMER, PRIMER_MUDA);
                        } else if selesai {
                            lencana_cat(pt, Pos2::new(x_teks + lebar_judul + 10.0, c.y - 11.0), "Selesai", SUKSES, SUKSES_MUDA);
                        }
                        let g = teks_potong(pt, &ket, egui::FontId::proportional(13.0), TEKS_LEMBUT, lebar_teks);
                        pt.galley(Pos2::new(x_teks, c.y + 3.0), g, TEKS_LEMBUT);

                        if let Some(a) = a {
                            let (isi, latar, garis) = if sekarang { (Color32::WHITE, PRIMER, PRIMER) } else { (TEKS_SEDANG, KARTU, GARIS_TEGAS) };
                            let kotak = Rect::from_min_size(Pos2::new(baris.right() - lebar_tombol, c.y - 18.0), Vec2::new(lebar_tombol, 36.0));
                            let b = egui::Button::image_and_text(gambar_ikon("alt-arrow-right", isi, 16.0), sedang(tombol_t, 13.5).color(isi))
                                .fill(latar)
                                .stroke(Stroke::new(1.0, garis))
                                .corner_radius(CornerRadius::same(8));
                            // Anak ui terpisah agar tombol tidak menggeser posisi baris berikutnya.
                            let mut anak = ui.new_child(egui::UiBuilder::new().max_rect(kotak));
                            if anak.add_sized(kotak.size(), b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                aksi.set(Some(a));
                            }
                        }
                        sebelumnya_selesai = selesai;
                    }
                });

                if !d.peringatan.is_empty() {
                    ui.add_space(12.0);
                    kartu(ui, |ui| {
                        egui::CollapsingHeader::new(semi(format!("{} catatan tentang isi file Excel", d.peringatan.len()), 14.0))
                            .id_salt("peringatan")
                            .show(ui, |ui| {
                                for w in &d.peringatan {
                                    ui.horizontal_top(|ui| {
                                        ikon(ui, "danger-triangle", PERINGATAN, 15.0);
                                        ui.add(egui::Label::new(teks(w, 13.0)).wrap());
                                    });
                                }
                            });
                    });
                }
            });
        });
        self.jalankan(aksi.get());
    }

    fn ui_beranda_kosong(&self, ui: &mut egui::Ui, aksi: &Cell<Option<Aksi>>) {
        let melayang = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        tengah_maks(ui, 780.0, |ui| {
            ui.add_space(12.0);
            kartu_margin(ui, 28, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(tebal("Mulai dengan file Excel dari Dapodik", 20.0));
                    ui.label(lembut("Aplikasi membaca Daftar Peserta Didik lalu mengisi lembar buku induk setiap anak secara otomatis."));
                });
                ui.add_space(18.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.0), Sense::click());
                let warna = if melayang || resp.hovered() { PRIMER } else { GARIS_TEGAS };
                ui.painter().rect_filled(rect, 12.0, if melayang { PRIMER_MUDA } else { PERMUKAAN });
                kotak_putus(ui.painter(), rect, warna);
                let mut isi = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(20.0)).layout(Layout::top_down(Align::Center)));
                isi.add_space(26.0);
                ikon_bulat(&mut isi, "cloud-upload", PRIMER, if melayang { KARTU } else { PRIMER_MUDA }, 56.0);
                isi.add_space(4.0);
                isi.label(semi(if melayang { "Lepaskan file di sini" } else { "Seret file Excel ke sini" }, 16.0));
                isi.label(lembut("atau"));
                let tombol_klik = tombol(&mut isi, JenisTombol::Utama, "folder-open", "Pilih File Excel").clicked();
                if tombol_klik || resp.clicked() {
                    aksi.set(Some(Aksi::PilihFile));
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(lembut("Format yang didukung: .xlsx, .xls").size(12.0));
                });
                if let Some(e) = &self.galat_excel {
                    ui.add_space(8.0);
                    pesan_judul(ui, Nada::Bahaya, "File tidak bisa dibaca", e.clone());
                }
            });
            ui.add_space(16.0);
            kartu(ui, |ui| {
                kepala_kartu(ui, "Cara mengambil file dari Dapodik", "", |_| {});
                ui.add_space(10.0);
                ui.columns(3, |c| {
                    for (i, (judul, ket)) in [
                        ("Buka Dapodik", "Masuk ke aplikasi Dapodik sekolah, lalu pilih menu Peserta Didik."),
                        ("Unduh Excel", "Klik tombol Unduh / Excel untuk menyimpan Daftar Peserta Didik."),
                        ("Masukkan ke sini", "Seret file itu ke kotak di atas, atau klik Pilih File Excel."),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let ui = &mut c[i];
                        ui.horizontal_top(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 13.0, PRIMER_MUDA);
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), huruf(FONT_SEMI, 12.5), PRIMER);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(semi(judul, 13.5));
                                ui.add(egui::Label::new(lembut(ket).size(12.5)).wrap());
                            });
                        });
                    }
                });
            });
            ui.add_space(16.0);
            pesan(ui, Nada::Info, "Data anak (NIK, nomor KK, alamat) hanya dibaca dan disimpan di komputer ini. Tidak ada yang dikirim ke internet.");
        });
    }

    // ------------------------------------------------------------ Data Anak
    fn ui_data_anak(&mut self, ui: &mut egui::Ui) {
        let Some(data) = &self.data else { return };
        let p = self.simpan.pengaturan.clone();
        let dasar = tahun_dasar(&p, Some(data));
        let kosong = self.kosong_semua(data, &p, dasar);
        let cari = self.cari.to_lowercase();
        let tampil: Vec<usize> = data
            .siswa
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                let k_ok = self.filter_data.cocok(s, &self.terpilih);
                let l_ok = match self.filter_lengkap {
                    FilterLengkap::Semua => true,
                    FilterLengkap::Belum => kosong[*i] > 0,
                    FilterLengkap::Lengkap => kosong[*i] == 0,
                };
                let c_ok = cari.is_empty()
                    || s.nama().to_lowercase().contains(&cari)
                    || s.ambil(&["NIPD"]).contains(&cari)
                    || s.ambil(&["NISN"]).contains(&cari);
                k_ok && l_ok && c_ok
            })
            .map(|(i, _)| i)
            .collect();
        let id_tampil: Vec<String> = tampil.iter().map(|&i| data.siswa[i].id()).collect();
        let n_total = data.siswa.len();

        // ---- Panel detail di kanan
        egui::Panel::right("detail")
            .resizable(true)
            .default_size(430.0)
            .min_size(380.0)
            .max_size(620.0)
            .frame(egui::Frame::default().fill(KARTU).stroke(Stroke::new(1.0, GARIS)))
            .show(ui, |ui| self.ui_detail(ui, &id_tampil, dasar));

        let aksi = Cell::new(None);
        egui::CentralPanel::default().frame(egui::Frame::default().fill(LATAR).inner_margin(Margin { left: 24, right: 20, top: 20, bottom: 16 })).show(ui, |ui| {
            // ---- Bilah alat
            ui.horizontal(|ui| {
                kotak_cari(ui, &mut self.cari, "Cari nama, NISN, atau no. induk…", 250.0);
                ui.add_space(4.0);
                if let Some(d) = &self.data {
                    pilih_cakupan(ui, "filter_data", &mut self.filter_data, d, &self.terpilih, false, 230.0);
                }
                segmen(
                    ui,
                    &mut self.filter_lengkap,
                    &[
                        (FilterLengkap::Semua, "Semua status".into()),
                        (FilterLengkap::Belum, "Belum lengkap".into()),
                        (FilterLengkap::Lengkap, "Lengkap".into()),
                    ],
                );
            });
            ui.add_space(12.0);

            // ---- Tabel
            let Some(data) = &self.data else { return };
            let tinggi_tabel = (ui.available_height() - 34.0).max(200.0);
            let mut klik_aktif: Option<String> = None;
            let mut ganti_centang: Option<String> = None;
            let mut centang_semua: Option<bool> = None;
            egui::Frame::default()
                .fill(KARTU)
                .stroke(Stroke::new(1.0, GARIS))
                .corner_radius(CornerRadius::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(tinggi_tabel);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let lebar = ui.available_width();
                    // Kolom: centang, nama (lentur), kelompok, no induk, TA, kelengkapan
                    let x_kel = lebar - 470.0;
                    let x_induk = lebar - 360.0;
                    let x_ta = lebar - 268.0;
                    let x_lengkap = lebar - 160.0;
                    let lebar_nama = (x_kel - 92.0).max(80.0);

                    // Kepala tabel
                    let (kepala, resp_k) = ui.allocate_exact_size(Vec2::new(lebar, 40.0), Sense::click());
                    let pt = ui.painter();
                    pt.rect_filled(kepala, CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }, PERMUKAAN);
                    pt.rect_filled(Rect::from_min_size(Pos2::new(kepala.left(), kepala.bottom() - 1.0), Vec2::new(lebar, 1.0)), 0.0, GARIS);
                    let semua = !id_tampil.is_empty() && id_tampil.iter().all(|i| self.terpilih.contains(i));
                    let sebagian = !semua && id_tampil.iter().any(|i| self.terpilih.contains(i));
                    let kotak_k = Rect::from_center_size(Pos2::new(kepala.left() + 26.0, kepala.center().y), Vec2::splat(18.0));
                    cat_centang(pt, kotak_k, semua, sebagian);
                    for (x, t) in [(48.0, "Nama anak"), (x_kel, "Rombel"), (x_induk, "No. induk"), (x_ta, "Tahun ajaran"), (x_lengkap, "Kelengkapan")] {
                        pt.text(Pos2::new(kepala.left() + x, kepala.center().y), Align2::LEFT_CENTER, t.to_uppercase(), huruf(FONT_SEMI, 11.0), TEKS_LEMBUT);
                    }
                    if resp_k.clicked() && resp_k.interact_pointer_pos().map(|p| kotak_k.expand(10.0).contains(p)).unwrap_or(false) {
                        centang_semua = Some(!semua);
                    }

                    let tinggi_baris = 58.0;
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(tinggi_tabel - 41.0)
                        .show_rows(ui, tinggi_baris, tampil.len(), |ui, rentang| {
                            for i in rentang {
                                let idx = tampil[i];
                                let s = &data.siswa[idx];
                                let id = s.id();
                                let k = kelompok_dari_rombel(&s.rombel());
                                let (warna, latar) = warna_kelompok(&k);
                                let dicentang = self.terpilih.contains(&id);
                                let aktif = self.aktif.as_deref() == Some(id.as_str());
                                let kurang = kosong[idx];

                                let (r, resp) = ui.allocate_exact_size(Vec2::new(lebar, tinggi_baris), Sense::click());
                                let pt = ui.painter();
                                if aktif {
                                    pt.rect_filled(r, 0.0, PRIMER_MUDA);
                                    pt.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, PRIMER);
                                } else if resp.hovered() {
                                    pt.rect_filled(r, 0.0, PERMUKAAN);
                                }
                                pt.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 1.0), Vec2::new(lebar, 1.0)), 0.0, GARIS_LEMBUT);

                                let kotak = Rect::from_center_size(Pos2::new(r.left() + 26.0, r.center().y), Vec2::splat(18.0));
                                cat_centang(pt, kotak, dicentang, false);
                                cat_avatar_foto(pt, Pos2::new(r.left() + 66.0, r.center().y), 34.0, s, warna, latar);
                                let g = teks_potong(pt, &s.nama(), huruf(FONT_SEMI, 13.5), TEKS, lebar_nama);
                                pt.galley(Pos2::new(r.left() + 92.0, r.center().y - 17.0), g, TEKS);
                                let nisn = s.ambil(&["NISN"]);
                                let sub = if nisn.is_empty() { nama_kelompok(&k) } else { format!("NISN {nisn}  ·  {}", nama_kelompok(&k)) };
                                let g = teks_potong(pt, &sub, egui::FontId::proportional(12.0), TEKS_LEMBUT, lebar_nama);
                                pt.galley(Pos2::new(r.left() + 92.0, r.center().y + 2.0), g, TEKS_LEMBUT);

                                let rombel_s = s.rombel();
                                lencana_cat(pt, Pos2::new(r.left() + x_kel, r.center().y), if rombel_s.trim().is_empty() { "-" } else { rombel_s.trim() }, warna, latar);
                                pt.text(Pos2::new(r.left() + x_induk, r.center().y), Align2::LEFT_CENTER, s.ambil(&["NIPD"]), huruf(FONT_SEDANG, 13.0), TEKS_SEDANG);
                                pt.text(
                                    Pos2::new(r.left() + x_ta, r.center().y),
                                    Align2::LEFT_CENTER,
                                    teks_tahun_ajaran(tahun_siswa(&p, dasar, s)),
                                    huruf(FONT_SEDANG, 13.0),
                                    TEKS_SEDANG,
                                );
                                if kurang == 0 {
                                    lencana_cat(pt, Pos2::new(r.left() + x_lengkap, r.center().y), "Lengkap", SUKSES, SUKSES_MUDA);
                                } else {
                                    let terisi = JUMLAH_ISIAN_WAJIB.saturating_sub(kurang);
                                    let bar = Rect::from_min_size(Pos2::new(r.left() + x_lengkap, r.center().y - 9.0), Vec2::new(64.0, 6.0));
                                    cat_kemajuan(pt, bar, terisi as f32 / JUMLAH_ISIAN_WAJIB as f32, PERINGATAN);
                                    pt.text(
                                        Pos2::new(r.left() + x_lengkap, r.center().y + 7.0),
                                        Align2::LEFT_CENTER,
                                        format!("{kurang} belum diisi"),
                                        huruf(FONT_SEDANG, 11.5),
                                        TEKS_LEMBUT,
                                    );
                                }

                                if resp.clicked() {
                                    let pos = resp.interact_pointer_pos().unwrap_or_default();
                                    if kotak.expand(12.0).contains(pos) {
                                        ganti_centang = Some(id.clone());
                                    } else {
                                        klik_aktif = Some(id.clone());
                                    }
                                }
                                if resp.double_clicked() {
                                    aksi.set(Some(Aksi::PratinjauAnak(idx)));
                                }
                                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            }
                        });
                    if tampil.is_empty() {
                        ui.add_space(30.0);
                        ui.vertical_centered(|ui| {
                            ikon_bulat(ui, "magnifer", TEKS_LEMBUT, GARIS_LEMBUT, 48.0);
                            ui.label(semi("Tidak ada anak yang cocok", 14.0));
                            ui.label(lembut("Coba ubah kata pencarian atau filter."));
                        });
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(lembut(format!(
                    "Menampilkan {} dari {} anak  ·  {} dicentang untuk dicetak  ·  klik dua kali untuk pratinjau",
                    tampil.len(),
                    n_total,
                    self.terpilih.len()
                )).size(12.0));
            });

            if centang_semua.is_some() || ganti_centang.is_some() {
                // Mengubah centang berarti ingin mencetak anak yang dicentang.
                self.cakupan = Cakupan::Dicentang;
            }
            if let Some(v) = centang_semua {
                for i in &id_tampil {
                    if v {
                        self.terpilih.insert(i.clone());
                    } else {
                        self.terpilih.remove(i);
                    }
                }
            }
            if let Some(id) = ganti_centang {
                if !self.terpilih.remove(&id) {
                    self.terpilih.insert(id);
                }
            }
            if let Some(id) = klik_aktif {
                self.aktif = Some(id);
            }
        });
        self.jalankan(aksi.get());
    }

    fn ui_detail(&mut self, ui: &mut egui::Ui, id_tampil: &[String], dasar: i32) {
        let kode_lembar = self.kode_lembar();
        let mut ke_pratinjau = false;
        // true = pilih/ganti foto, false = hapus foto
        let mut aksi_foto: Option<bool> = None;
        let mut pesan_toast: Option<String> = None;
        // Perubahan sel Excel: (kunci kolom, nilai baru); true = simpan ke file, false = batalkan semua.
        let mut ubah_sel: Option<(String, String)> = None;
        let mut aksi_excel: Option<bool> = None;
        let mut ke_riwayat = false;
        self.riwayat();
        {
            let Self { data, simpan, aktif, tab_detail, terpilih, cakupan, riwayat_cache, .. } = self;
            let (Some(data), Some(id)) = (data.as_ref(), aktif.clone()) else {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ikon_bulat(ui, "user-rounded", PRIMER, PRIMER_MUDA, 56.0);
                    ui.label(semi("Belum ada anak yang dipilih", 15.0));
                    ui.label(lembut("Klik nama anak di tabel untuk melihat datanya."));
                });
                return;
            };
            let Some(s) = data.siswa.iter().find(|s| s.id() == id) else { return };
            let p = simpan.pengaturan.clone();
            let hitung = hitung_isian(s, &p, data, dasar);
            let k = hitung.get("kelompok").cloned().unwrap_or_default();
            let (warna, latar) = warna_kelompok(&k);
            let posisi = id_tampil.iter().position(|x| *x == id);
            let mut pindah: Option<String> = None;

            // Kepala panel
            egui::Frame::default().inner_margin(Margin { left: 20, right: 20, top: 18, bottom: 0 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r_av, _) = ui.allocate_exact_size(Vec2::new(46.0, 60.0), Sense::hover());
                    match crate::foto::berkas(&id).and_then(|f| crate::foto::tekstur(ui.ctx(), &f, true)) {
                        Some(t) => {
                            ui.painter().add(egui::epaint::RectShape::filled(r_av, 6.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
                            ui.painter().rect_stroke(r_av, 6.0, Stroke::new(1.0, GARIS), egui::StrokeKind::Inside);
                        }
                        None => cat_avatar(ui.painter(), r_av.center(), 46.0, &s.nama(), warna, latar),
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.set_max_width(ui.available_width() - 90.0);
                        ui.add(egui::Label::new(semi(s.nama(), 15.5)).wrap());
                        ui.label(lembut(format!(
                            "{}  ·  {}  ·  No. induk {}  ·  TA {}",
                            nama_rombel(&s.rombel()),
                            nama_kelompok(&k),
                            hitung.get("no_induk").cloned().unwrap_or_default(),
                            hitung.get("tahun_ajaran").cloned().unwrap_or_default()
                        )).size(12.0));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let sesudah = posisi.and_then(|p| id_tampil.get(p + 1));
                        let sebelum = posisi.and_then(|p| p.checked_sub(1)).and_then(|i| id_tampil.get(i));
                        if ui.add_enabled_ui(sesudah.is_some(), |ui| tombol_ikon(ui, "alt-arrow-right", "Anak berikutnya")).inner.clicked() {
                            pindah = sesudah.cloned();
                        }
                        if ui.add_enabled_ui(sebelum.is_some(), |ui| tombol_ikon(ui, "alt-arrow-left", "Anak sebelumnya")).inner.clicked() {
                            pindah = sebelum.cloned();
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let mut dicetak = terpilih.contains(&id);
                    if ui.checkbox(&mut dicetak, sedang("Dicentang", 13.0)).changed() {
                        *cakupan = Cakupan::Dicentang;
                        if dicetak {
                            terpilih.insert(id.clone());
                        } else {
                            terpilih.remove(&id);
                        }
                    }
                    ui.add_space(10.0);
                    let ada_foto = crate::foto::berkas(&id).is_some();
                    if tautan(ui, "user-id", if ada_foto { "Ganti foto" } else { "Tambah foto" })
                        .on_hover_text("Pas foto 3 x 4 (JPG/PNG). Bisa juga diseret ke sini.")
                        .clicked()
                    {
                        aksi_foto = Some(true);
                    }
                    if ada_foto && tautan(ui, "trash-bin-minimalistic", "Hapus").clicked() {
                        aksi_foto = Some(false);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tombol(ui, JenisTombol::Sekunder, "eye", "Lihat pratinjau").clicked() {
                            ke_pratinjau = true;
                        }
                    });
                });
                ui.add_space(10.0);
                tab_garis(
                    ui,
                    tab_detail,
                    &[(TabDetail::Lengkapi, "pen-2", "Lengkapi"), (TabDetail::Semua, "clipboard-list", "Isian lembar"), (TabDetail::Excel, "file-text", "Data Excel")],
                );
            });

            let ubahan_semua = &mut simpan.ubahan;
            let mut samakan: Option<(String, String)> = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("isi_detail").show(ui, |ui| {
                egui::Frame::default().inner_margin(Margin { left: 20, right: 20, top: 6, bottom: 24 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let ubahan = ubahan_semua.entry(id.clone()).or_default();
                    match *tab_detail {
                        TabDetail::Lengkapi => {
                            pesan(ui, Nada::Info, "Data berikut tidak ada di Excel. Isi jika diketahui; yang dikosongkan dicetak \"-\".");
                            ui.add_space(6.0);
                            for m in ISIAN_MANUAL {
                                let asli = hitung.get(m.kode).cloned().unwrap_or_default();
                                let diubah = ubahan.get(m.kode).cloned();
                                let mut nilai = diubah.clone().unwrap_or_else(|| asli.clone());
                                let terisi = !nilai.trim().is_empty();
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ikon(ui, m.ikon, TEKS_LEMBUT, 16.0);
                                    ui.label(sedang(m.label, 13.0).color(TEKS_SEDANG));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if terisi {
                                            ui.label(sedang("Terisi", 12.0).color(SUKSES));
                                            ikon(ui, "check-circle", SUKSES, 14.0);
                                        }
                                    });
                                });
                                let r = isian_teks(ui, &mut nilai, m.contoh);
                                let mut baru: Option<String> = if r.changed() { Some(nilai.clone()) } else { None };
                                if !m.pilihan.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                        for pil_t in m.pilihan {
                                            if pil(ui, nilai == *pil_t, pil_t).clicked() {
                                                baru = Some(pil_t.to_string());
                                            }
                                        }
                                    });
                                }
                                if let Some(b) = baru {
                                    if b == asli {
                                        ubahan.remove(m.kode);
                                    } else {
                                        ubahan.insert(m.kode.to_string(), b.clone());
                                    }
                                    nilai = b;
                                }
                                if m.bisa_disamakan && !nilai.trim().is_empty() {
                                    if tautan(ui, "copy", "Terapkan ke anak lain yang masih kosong")
                                        .on_hover_text("Isi yang sama dipakai untuk semua anak yang dicentang dan isiannya masih kosong")
                                        .clicked()
                                    {
                                        samakan = Some((m.kode.to_string(), nilai.clone()));
                                    }
                                }
                                ui.add_space(4.0);
                            }
                        }
                        TabDetail::Excel => {
                            let sumber = crate::isian::sumber_kolom(data, &p);
                            let ubah_anak = simpan.ubahan_excel.get(&id).cloned().unwrap_or_default();
                            let n_total: usize = data.siswa.iter().filter_map(|x| simpan.ubahan_excel.get(&x.id())).map(|u| u.len()).sum();
                            if n_total > 0 {
                                egui::Frame::default()
                                    .fill(PERINGATAN_MUDA)
                                    .stroke(Stroke::new(1.0, PERINGATAN))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(semi(format!("{n_total} perubahan belum disimpan ke file Excel"), 13.0));
                                        ui.label(lembut("Sudah dipakai di pratinjau & cetak. Simpan agar file Excel ikut berubah.").size(12.0));
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            if tombol(ui, JenisTombol::Utama, "file-check", "Simpan ke Excel").clicked() {
                                                aksi_excel = Some(true);
                                            }
                                            if tombol(ui, JenisTombol::Sekunder, "", "Batalkan semua").clicked() {
                                                aksi_excel = Some(false);
                                            }
                                        });
                                    });
                                ui.add_space(8.0);
                            }
                            let dicetak = |k: &str| sumber.get(k).is_some_and(|v| v.iter().any(|c| kode_lembar.contains(*c)));
                            let n_cetak = data.kolom.iter().filter(|k| dicetak(&k.kunci)).count();
                            pesan(ui, Nada::Info, "Semua kolom dari file Excel. Klik isinya untuk mengubah, lalu tekan \"Simpan ke Excel\". Menambah kolom baru belum bisa.");
                            ui.add_space(6.0);
                            ui.label(lembut(format!("{} kolom  ·  {n_cetak} dicetak  ·  {} tidak dicetak", data.kolom.len(), data.kolom.len() - n_cetak)).size(12.5));
                            ui.add_space(6.0);
                            let lebar = ui.available_width();
                            let lebar_label = (lebar * 0.36).clamp(110.0, 180.0);
                            let lebar_lencana = 92.0;
                            let lebar_nilai = (lebar - lebar_label - lebar_lencana - 16.0).max(80.0);
                            for (i, k) in data.kolom.iter().enumerate() {
                                if i > 0 {
                                    let y = ui.cursor().top();
                                    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, GARIS_LEMBUT));
                                }
                                let nilai = s.kolom.get(&k.kunci).cloned().unwrap_or_default();
                                let kode: Vec<&str> = sumber.get(&k.kunci).cloned().unwrap_or_default();
                                let cetak = dicetak(&k.kunci);
                                let dicocokkan = data.peta_aktif.iter().find(|(_, sumber)| *sumber == k.kunci).map(|(b, _)| b.clone());
                                ui.horizontal_top(|ui| {
                                    ui.allocate_ui_with_layout(Vec2::new(lebar_label, 26.0), Layout::left_to_right(Align::Center), |ui| {
                                        ui.set_min_width(lebar_label);
                                        ui.add(egui::Label::new(teks(&k.label, 12.5).color(TEKS_LEMBUT)).truncate()).on_hover_text(&k.label);
                                    });
                                    ui.allocate_ui_with_layout(Vec2::new(lebar_nilai, 26.0), Layout::left_to_right(Align::Center), |ui| {
                                        ui.set_min_width(lebar_nilai);
                                        let diubah = ubah_anak.get(&k.kunci);
                                        if s.kolom_terkunci(&k.kunci) {
                                            ui.add(egui::Label::new(teks(&nilai, 13.0)).wrap())
                                                .on_hover_text("Kolom ini menjadi kunci pengenal anak (foto & isian tersambung ke sini), jadi tidak bisa diubah dari aplikasi.");
                                        } else {
                                            let mut v = nilai.clone();
                                            let lebar_kotak = lebar_nilai - if diubah.is_some() { 24.0 } else { 0.0 };
                                            let mut te = TextEdit::singleline(&mut v)
                                                .hint_text("(kosong)")
                                                .desired_width(lebar_kotak)
                                                .margin(Margin::symmetric(6, 4))
                                                .font(egui::FontId::new(13.0, egui::FontFamily::Proportional));
                                            if diubah.is_some() {
                                                te = te.text_color(PRIMER);
                                            }
                                            let r = ui.add(te);
                                            if r.changed() {
                                                ubah_sel = Some((k.kunci.clone(), v));
                                            }
                                            if let Some(u) = diubah {
                                                let asli = if u.asli.trim().is_empty() { "(kosong)".to_string() } else { u.asli.clone() };
                                                r.on_hover_text(format!("Diubah, belum disimpan ke Excel.\nSebelumnya: {asli}"));
                                                if ui.add(egui::Button::new(teks("↺", 14.0).color(TEKS_LEMBUT)).frame(false)).on_hover_text(format!("Kembalikan: {asli}")).clicked() {
                                                    ubah_sel = Some((k.kunci.clone(), u.asli.clone()));
                                                }
                                            }
                                        }
                                    });
                                    ui.allocate_ui_with_layout(Vec2::new(lebar_lencana, 26.0), Layout::right_to_left(Align::Center), |ui| {
                                        ui.set_max_height(26.0);
                                        let tip = if cetak {
                                            let nama: Vec<String> = kode.iter().filter(|c| kode_lembar.contains(**c)).map(|c| crate::isian::label_isian(c).to_string()).collect();
                                            format!("Tercetak sebagai: {}", nama.join(", "))
                                        } else if !kode.is_empty() {
                                            format!(
                                                "Dibaca aplikasi, tetapi tidak ada di lembar cetak.\nBisa ditambahkan di bentuk lembar sendiri dengan kode {}",
                                                kode.iter().map(|c| format!("{{{{{c}}}}}")).collect::<Vec<_>>().join(", ")
                                            )
                                        } else {
                                            "Tidak dipakai di lembar buku induk. Hanya ditampilkan.".to_string()
                                        };
                                        let r = if cetak { lencana(ui, "Dicetak", SUKSES, SUKSES_MUDA) } else { lencana(ui, "Tidak dicetak", TEKS_LEMBUT, PERMUKAAN) };
                                        r.on_hover_text(tip);
                                    });
                                });
                                if let Some(b) = dicocokkan {
                                    let nama = KOLOM_PENTING.iter().find(|(x, _)| *x == b).map(|(_, l)| *l).unwrap_or("");
                                    ui.label(teks(format!("dicocokkan sebagai \"{nama}\""), 11.0).color(PRIMER));
                                }
                                ui.add_space(3.0);
                            }
                            // Riwayat perubahan anak ini.
                            let milik: Vec<&crate::riwayat::Catatan> = riwayat_cache.iter().flatten().filter(|c| c.id == id).collect();
                            ui.add_space(10.0);
                            egui::CollapsingHeader::new(semi(format!("Riwayat perubahan ({})", milik.len()), 13.5))
                                .id_salt("riwayat_anak")
                                .default_open(false)
                                .show(ui, |ui| {
                                    if milik.is_empty() {
                                        ui.label(lembut("Belum ada perubahan yang disimpan ke Excel untuk anak ini.").size(12.5));
                                    }
                                    for c in milik.iter().rev() {
                                        let kosong = |v: &str| if v.trim().is_empty() { "(kosong)".to_string() } else { v.to_string() };
                                        ui.label(lembut(format!("{}  ·  {}", waktu_indonesia(&c.waktu), c.kolom)).size(12.0));
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(teks(kosong(&c.lama), 12.5).color(TEKS_LEMBUT).strikethrough());
                                            ui.label(teks("→", 12.5).color(TEKS_LEMBUT));
                                            ui.label(teks(kosong(&c.baru), 12.5).color(PRIMER));
                                        });
                                        ui.add_space(4.0);
                                    }
                                    if tautan(ui, "history", "Lihat semua riwayat").clicked() {
                                        ke_riwayat = true;
                                    }
                                });
                        }
                        TabDetail::Semua => {
                            pesan(ui, Nada::Info, "Isian lembar buku induk. Boleh diperbaiki jika ada yang salah; yang diubah ditandai biru.");
                            ui.add_space(4.0);
                            let lebar = ui.available_width();
                            let lebar_label = (lebar * 0.38).clamp(120.0, 190.0);
                            let lebar_kotak = (lebar - lebar_label - 44.0).max(100.0);
                            for bagian in BAGIAN {
                                egui::CollapsingHeader::new(semi(*bagian, 14.0))
                                    .default_open(matches!(*bagian, "Identitas Anak"))
                                    .id_salt(*bagian)
                                    .show(ui, |ui| {
                                        for def in DAFTAR_ISIAN.iter().filter(|d| d.bagian == *bagian) {
                                            let asli = hitung.get(def.kode).cloned().unwrap_or_default();
                                            let diubah = ubahan.get(def.kode).cloned();
                                            let mut nilai = diubah.clone().unwrap_or_else(|| asli.clone());
                                            ui.horizontal(|ui| {
                                                let dicetak = kode_lembar.contains(def.kode);
                                                ui.allocate_ui_with_layout(Vec2::new(lebar_label, 30.0), Layout::top_down(Align::Min), |ui| {
                                                    ui.set_min_width(lebar_label);
                                                    ui.spacing_mut().item_spacing.y = 0.0;
                                                    if !dicetak {
                                                        ui.add_space(1.0);
                                                    } else {
                                                        ui.add_space(6.0);
                                                    }
                                                    let r = ui.add(egui::Label::new(teks(def.label, 13.0).color(TEKS_LEMBUT)).truncate());
                                                    if !dicetak {
                                                        ui.label(teks("tidak dicetak", 10.5).color(TEKS_PUDAR));
                                                    }
                                                    r
                                                })
                                                .inner
                                                .on_hover_text(if dicetak {
                                                    format!("{}\nKode di bentuk lembar: {{{{{}}}}}", def.label, def.kode)
                                                } else {
                                                    format!("{}\nTidak ada di lembar cetak. Bisa ditambahkan di bentuk lembar sendiri dengan kode {{{{{}}}}}", def.label, def.kode)
                                                });
                                                let mut te = TextEdit::singleline(&mut nilai).desired_width(lebar_kotak).hint_text("-").margin(Margin::symmetric(8, 5));
                                                if diubah.is_some() {
                                                    te = te.background_color(PRIMER_MUDA);
                                                }
                                                if ui.add(te).changed() {
                                                    if nilai == asli {
                                                        ubahan.remove(def.kode);
                                                    } else {
                                                        ubahan.insert(def.kode.to_string(), nilai.clone());
                                                    }
                                                }
                                                if diubah.is_some()
                                                    && ui
                                                        .add(egui::Button::image(gambar_ikon("restart", TEKS_LEMBUT, 15.0)).frame(false))
                                                        .on_hover_text(format!("Kembalikan ke data Excel: {}", if asli.is_empty() { "(kosong)" } else { &asli }))
                                                        .clicked()
                                                {
                                                    ubahan.remove(def.kode);
                                                }
                                            });
                                        }
                                    });
                            }
                        }
                    }
                });
            });
            if ubahan_semua.get(&id).map(|u| u.is_empty()).unwrap_or(false) {
                ubahan_semua.remove(&id);
            }

            if let Some((kode, nilai)) = samakan {
                let mut n = 0;
                for lain in data.siswa.iter().filter(|x| x.id() != id && terpilih.contains(&x.id())) {
                    let lid = lain.id();
                    let sudah = ubahan_semua.get(&lid).and_then(|u| u.get(&kode)).map(|v| !v.trim().is_empty()).unwrap_or(false);
                    if sudah {
                        continue;
                    }
                    let h = hitung_isian(lain, &p, data, dasar);
                    if h.get(&kode).map(|v| !v.trim().is_empty()).unwrap_or(false) {
                        continue;
                    }
                    ubahan_semua.entry(lid).or_default().insert(kode.clone(), nilai.clone());
                    n += 1;
                }
                pesan_toast = Some(if n == 0 { "Semua anak lain sudah terisi".to_string() } else { format!("\"{nilai}\" diterapkan ke {n} anak lain") });
            }
            if let Some(b) = pindah {
                *aktif = Some(b);
            }
            if ke_pratinjau {
                self.pratinjau_id = Some(id);
                self.halaman = Halaman::Pratinjau;
            }
        }
        if let (Some((k, v)), Some(id)) = (ubah_sel, self.aktif.clone()) {
            self.ubah_sel_excel(&id, &k, v);
        }
        if ke_riwayat {
            self.halaman = Halaman::Riwayat;
        }
        match aksi_excel {
            Some(true) => self.konfirmasi_excel = Some(String::new()),
            Some(false) => self.batalkan_ubahan_excel(),
            None => {}
        }
        if let (Some(f), Some(id)) = (aksi_foto, self.aktif.clone()) {
            if f {
                self.pilih_foto(&id);
            } else {
                crate::foto::hapus(&id);
                self.toast_baru("Foto dihapus", Nada::Info);
            }
        }
        if let Some(t) = pesan_toast {
            self.toast_baru(t, Nada::Info);
        }
    }

    // ------------------------------------------------------------ Pratinjau
    fn ui_pratinjau(&mut self, ui: &mut egui::Ui) {
        let daftar = self.daftar_cetak();
        if daftar.is_empty() {
            egui::CentralPanel::default().frame(egui::Frame::default().fill(LATAR).inner_margin(Margin::same(28))).show(ui, |ui| {
                tengah_maks(ui, 560.0, |ui| {
                    kartu(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ikon_bulat(ui, "eye", PRIMER, PRIMER_MUDA, 56.0);
                            ui.label(semi("Tidak ada anak pada pilihan ini", 15.0));
                            ui.label(lembut("Pilih semua anak, satu kelompok, atau satu rombel. Atau centang anak di halaman Data Anak."));
                            ui.add_space(6.0);
                            if let Some(d) = &self.data {
                                pilih_cakupan(ui, "cakupan_kosong", &mut self.cakupan, d, &self.terpilih, true, 300.0);
                            }
                            ui.add_space(6.0);
                            if tombol(ui, JenisTombol::Utama, "users-group-two-rounded", "Buka Data Anak").clicked() {
                                self.halaman = Halaman::DataAnak;
                            }
                        });
                    });
                });
            });
            return;
        }
        let id = match &self.pratinjau_id {
            Some(i) if daftar.contains(i) => i.clone(),
            _ => self.aktif.clone().filter(|a| daftar.contains(a)).unwrap_or_else(|| daftar[0].clone()),
        };
        self.pratinjau_id = Some(id.clone());
        self.siapkan_pratinjau(&id);
        let Some(data) = &self.data else { return };
        let pos = daftar.iter().position(|x| *x == id).unwrap_or(0);
        let mut pindah: Option<String> = None;

        // ---- Daftar anak (kiri)
        let cari = self.cari_pratinjau.to_lowercase();
        let tampil: Vec<&Siswa> = data
            .siswa
            .iter()
            .filter(|s| self.cakupan.cocok(s, &self.terpilih))
            .filter(|s| cari.is_empty() || s.nama().to_lowercase().contains(&cari))
            .collect();
        egui::Panel::left("daftar_pratinjau")
            .resizable(false)
            .default_size(268.0)
            .min_size(268.0)
            .max_size(268.0)
            .frame(egui::Frame::default().fill(KARTU).stroke(Stroke::new(1.0, GARIS)))
            .show(ui, |ui| {
                egui::Frame::default().inner_margin(Margin { left: 14, right: 14, top: 16, bottom: 10 }).show(ui, |ui| {
                    ui.label(semi("Tampilkan", 14.0));
                    ui.add_space(2.0);
                    pilih_cakupan(ui, "cakupan_pratinjau", &mut self.cakupan, data, &self.terpilih, true, ui.available_width() - 24.0);
                    ui.add_space(4.0);
                    kotak_cari(ui, &mut self.cari_pratinjau, "Cari nama…", ui.available_width() - 22.0);
                });
                pemisah(ui);
                let lebar = ui.available_width();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 50.0, tampil.len(), |ui, rentang| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for i in rentang {
                        let s = tampil[i];
                        let sid = s.id();
                        let k = kelompok_dari_rombel(&s.rombel());
                        let (w, l) = warna_kelompok(&k);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(lebar, 50.0), Sense::click());
                        let pt = ui.painter();
                        let dipilih = sid == id;
                        if dipilih {
                            pt.rect_filled(r, 0.0, PRIMER_MUDA);
                            pt.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, PRIMER);
                        } else if resp.hovered() {
                            pt.rect_filled(r, 0.0, PERMUKAAN);
                        }
                        cat_avatar_foto(pt, Pos2::new(r.left() + 30.0, r.center().y), 30.0, s, w, l);
                        let g = teks_potong(pt, &s.nama(), huruf(FONT_SEMI, 13.0), if dipilih { PRIMER } else { TEKS }, lebar - 70.0);
                        pt.galley(Pos2::new(r.left() + 54.0, r.center().y - 16.0), g, TEKS);
                        pt.text(Pos2::new(r.left() + 54.0, r.center().y + 8.0), Align2::LEFT_CENTER, nama_rombel(&s.rombel()), huruf(FONT_SEDANG, 11.5), TEKS_LEMBUT);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            pindah = Some(sid);
                        }
                    }
                });
            });

        // ---- Bilah alat pratinjau
        let s = data.siswa.iter().find(|s| s.id() == id);
        let mut zoom = self.zoom;
        egui::Panel::top("alat_pratinjau")
            .frame(egui::Frame::default().fill(KARTU).stroke(Stroke::new(1.0, GARIS)).inner_margin(Margin::symmetric(20, 10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(s) = s {
                        let k = kelompok_dari_rombel(&s.rombel());
                        let (w, l) = warna_kelompok(&k);
                        ui.label(semi(s.nama(), 15.0));
                        lencana(ui, &nama_rombel(&s.rombel()), w, l);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui.add_enabled_ui(pos + 1 < daftar.len(), |ui| tombol_ikon(ui, "alt-arrow-right", "Anak berikutnya (→)")).inner.clicked() {
                            pindah = daftar.get(pos + 1).cloned();
                        }
                        ui.label(sedang(format!("{} / {}", pos + 1, daftar.len()), 13.0).color(TEKS_LEMBUT));
                        if ui.add_enabled_ui(pos > 0, |ui| tombol_ikon(ui, "alt-arrow-left", "Anak sebelumnya (←)")).inner.clicked() {
                            pindah = pos.checked_sub(1).and_then(|i| daftar.get(i)).cloned();
                        }
                        ui.add_space(12.0);
                        // Tata letak kanan-ke-kiri membalik urutan, jadi daftar ditulis terbalik.
                        segmen(ui, &mut zoom, &[(150, "150%".into()), (100, "100%".into()), (75, "75%".into()), (0, "Pas layar".into())]);
                        ikon(ui, "magnifer-zoom-in", TEKS_LEMBUT, 17.0);
                    });
                });
            });
        self.zoom = zoom;

        // ---- Halaman kertas
        egui::CentralPanel::default().frame(egui::Frame::default().fill(LATAR_KERTAS)).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).id_salt(("kertas", id.as_str())).show(ui, |ui| {
                ui.add_space(24.0);
                match self.pratinjau.as_ref().map(|c| &c.dokumen) {
                    Some(Ok(d)) => {
                        let tersedia = ui.available_width();
                        let tinggi = ui.ctx().content_rect().height() - 200.0;
                        let lebar_px = if zoom == 0 {
                            let dua = (tersedia - 90.0) / 2.0;
                            let pas_tinggi = tinggi * d.lebar / d.tinggi;
                            dua.min(pas_tinggi.max(dua * 0.75)).max(260.0)
                        } else {
                            d.lebar / 1440.0 * 96.0 * zoom as f32 / 100.0
                        };
                        pratinjau::tampilkan(ui, d, lebar_px, true);
                    }
                    Some(Err(e)) => {
                        tengah_maks(ui, 560.0, |ui| pesan_judul(ui, Nada::Bahaya, "Pratinjau tidak bisa dibuat", e.clone()));
                    }
                    None => {}
                }
                ui.add_space(16.0);
            });
        });

        // Panah kiri/kanan di keyboard.
        if !ui.ctx().egui_wants_keyboard_input() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowRight) {
                    if let Some(b) = daftar.get(pos + 1) {
                        pindah = Some(b.clone());
                    }
                }
                if i.key_pressed(egui::Key::ArrowLeft) && pos > 0 {
                    pindah = daftar.get(pos - 1).cloned();
                }
            });
        }
        if let Some(b) = pindah {
            self.pratinjau_id = Some(b);
        }
    }

    // ------------------------------------------------------------ Cetak
    fn ui_cetak(&mut self, ui: &mut egui::Ui) {
        let Some(data) = &self.data else { return };
        let aksi = Cell::new(None);
        let p0 = self.simpan.pengaturan.clone();
        let dasar = tahun_dasar(&p0, Some(data));
        let dicetak: Vec<&Siswa> = data.siswa.iter().filter(|s| self.cakupan.cocok(s, &self.terpilih)).collect();
        let grup = ringkas_kelompok(dicetak.iter().copied(), &p0, dasar);
        let mut per_rombel: BTreeMap<(String, i32), usize> = BTreeMap::new();
        for s in &dicetak {
            *per_rombel.entry((s.rombel().trim().to_string(), tahun_siswa(&p0, dasar, s))).or_default() += 1;
        }
        let n = dicetak.len();
        let teks_cakupan = self.cakupan.teks();
        let n_file = match p0.mode_cetak {
            ModeCetak::PerKelompok => grup.len(),
            ModeCetak::PerRombel => per_rombel.len(),
            ModeCetak::SatuFile => usize::from(n > 0),
            ModeCetak::PerSiswa => n,
        };
        let nama_lembar = if p0.pakai_template_sendiri {
            Path::new(&p0.template_sendiri).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "(belum dipilih)".into())
        } else {
            "Bentuk bawaan aplikasi".to_string()
        };

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::default().inner_margin(Margin::same(28)).show(ui, |ui| {
                tengah_maks(ui, 1180.0, |ui| {
                    let simpan = &mut self.simpan;
                    dua_kolom(
                        ui,
                        0.62,
                        |ui| {
                            let p = &mut simpan.pengaturan;
                            kartu(ui, |ui| {
                                kepala_kartu(ui, "Yang dicetak", "Semua anak, satu kelompok, satu rombel, atau anak yang dicentang", |_| {});
                                ui.add_space(10.0);
                                pilih_cakupan(ui, "cakupan_cetak", &mut self.cakupan, data, &self.terpilih, true, ui.available_width() - 24.0);
                            });
                            ui.add_space(12.0);
                            kartu(ui, |ui| {
                                kepala_kartu(ui, "Kertas & bentuk lembar", "", |ui| {
                                    if tautan(ui, "pen-2", "Ubah bentuk lembar").clicked() {
                                        aksi.set(Some(Aksi::Atur(TabPengaturan::Lembar)));
                                    }
                                });
                                ui.add_space(10.0);
                                if p.pakai_template_sendiri {
                                    baris_info(ui, "Bentuk lembar", &nama_lembar, 120.0);
                                    ui.label(lembut("Ukuran kertas mengikuti file Word bentuk lembar sendiri."));
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.allocate_ui_with_layout(Vec2::new(120.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
                                            ui.set_min_width(120.0);
                                            ui.label(teks("Ukuran kertas", 13.0).color(TEKS_LEMBUT));
                                        });
                                        segmen(ui, &mut p.kertas, &[(Kertas::A4, "A4".into()), (Kertas::F4, "F4 / Folio".into())]);
                                    });
                                    baris_info(ui, "Bentuk lembar", &nama_lembar, 120.0);
                                }
                            });
                            ui.add_space(12.0);
                            kartu(ui, |ui| {
                                kepala_kartu(ui, "Pilihan file Word", "Hanya dipakai jika menyimpan sebagai file Word", |_| {});
                                ui.add_space(10.0);
                                for (m, ik, j, ket, saran) in [
                                    (ModeCetak::PerKelompok, "folder-with-files", "Satu file per kelompok", "Kelompok A dan B dalam file terpisah. Paling praktis.", Some("Disarankan")),
                                    (ModeCetak::PerRombel, "layers-minimalistic", "Satu file per rombel", "A1, A2, B1, dan seterusnya dalam file terpisah.", None),
                                    (ModeCetak::SatuFile, "document-text", "Semua dalam satu file", "Semua anak dalam satu dokumen, cocok untuk cetak sekaligus.", None),
                                    (ModeCetak::PerSiswa, "user-id", "Satu file per anak", "Setiap anak punya file sendiri.", None),
                                ] {
                                    if pilihan_radio(ui, p.mode_cetak == m, ik, j, ket, saran) {
                                        p.mode_cetak = m;
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                            ui.add_space(12.0);
                            kartu(ui, |ui| {
                                kepala_kartu(ui, "Lokasi penyimpanan", "Folder tempat file Word disimpan", |_| {});
                                ui.add_space(10.0);
                                egui::Frame::default()
                                    .fill(PERMUKAAN)
                                    .stroke(Stroke::new(1.0, GARIS))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(12, 9))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ikon(ui, "folder-open", TEKS_LEMBUT, 17.0);
                                            ui.add(egui::Label::new(teks(&p.folder_hasil, 13.0)).truncate()).on_hover_text(&p.folder_hasil);
                                        });
                                    });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if tombol(ui, JenisTombol::Sekunder, "folder-open", "Ganti folder").clicked() {
                                        aksi.set(Some(Aksi::GantiFolder));
                                    }
                                    if tombol(ui, JenisTombol::Hantu, "folder-with-files", "Buka folder").clicked() {
                                        aksi.set(Some(Aksi::BukaFolder));
                                    }
                                });
                            });
                        },
                        |ui| {
                            kartu(ui, |ui| {
                                kepala_kartu(ui, "Ringkasan", "", |_| {});
                                ui.add_space(10.0);
                                let lebar = 118.0;
                                baris_info(ui, "Yang dicetak", &teks_cakupan, lebar);
                                baris_info(ui, "Jumlah anak", &format!("{n} anak"), lebar);
                                baris_info(ui, "Perkiraan", &format!("{} halaman", n * 2), lebar);
                                for ((k, t), j) in &grup {
                                    baris_info(ui, &nama_kelompok(k), &format!("{j} anak  ·  TA {}", teks_tahun_ajaran(*t)), lebar);
                                }
                                let rombel_t = per_rombel.iter().map(|((r, _), j)| format!("{} ({j})", if r.is_empty() { "-" } else { r })).collect::<Vec<_>>().join(", ");
                                baris_info(ui, "Rombel", &rombel_t, lebar);
                                baris_info(ui, "File dibuat", &format!("{n_file} file Word"), lebar);
                                ui.add_space(12.0);
                                if ui.add_enabled_ui(n > 0, |ui| tombol_lebar(ui, JenisTombol::Utama, "printer-minimalistic", "Cetak Sekarang")).inner.clicked() {
                                    aksi.set(Some(Aksi::BukaCetak));
                                }
                                ui.add_space(2.0);
                                if ui.add_enabled_ui(n > 0, |ui| tombol_lebar(ui, JenisTombol::Sekunder, "file-check", "Simpan sebagai File Word")).inner.clicked() {
                                    aksi.set(Some(Aksi::Buat));
                                }
                                ui.add_space(2.0);
                                if ui.add_enabled_ui(n > 0, |ui| tombol_lebar(ui, JenisTombol::Sekunder, "eye", "Lihat Pratinjau")).inner.clicked() {
                                    aksi.set(Some(Aksi::Ke(Halaman::Pratinjau)));
                                }
                                if n == 0 {
                                    ui.add_space(6.0);
                                    pesan(ui, Nada::Peringatan, "Tidak ada anak pada pilihan \"Yang dicetak\".");
                                }
                            });
                        },
                    );

                    // ---- Hasil
                    match &self.hasil {
                        None => {}
                        Some(Err(e)) => {
                            ui.add_space(16.0);
                            pesan_judul(ui, Nada::Bahaya, "Dokumen gagal dibuat", e.clone());
                        }
                        Some(Ok(h)) => {
                            ui.add_space(16.0);
                            kartu(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ikon_bulat(ui, "check-circle", SUKSES, SUKSES_MUDA, 42.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(semi(format!("{} file Word berhasil dibuat", h.file.len()), 15.0));
                                        ui.label(lembut(format!("Berisi lembar buku induk {} anak. Buka file lalu cetak dari Word (Ctrl + P / Command + P).", h.jumlah_siswa)));
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if tombol(ui, JenisTombol::Sekunder, "folder-open", "Buka folder").clicked() {
                                            let _ = open::that_detached(&h.folder);
                                        }
                                    });
                                });
                                ui.add_space(12.0);
                                egui::Frame::default()
                                    .stroke(Stroke::new(1.0, GARIS))
                                    .corner_radius(CornerRadius::same(10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        for (i, f) in h.file.iter().take(12).enumerate() {
                                            if i > 0 {
                                                pemisah(ui);
                                            }
                                            egui::Frame::default().inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ikon_kotak(ui, "file-text", INFO, INFO_MUDA, 32.0);
                                                    let nama = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 0.0;
                                                        ui.label(sedang(nama, 13.5));
                                                        let ukuran = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
                                                        ui.label(lembut(format!("Dokumen Word  ·  {} KB", ukuran / 1024)).size(12.0));
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if tombol(ui, JenisTombol::Sekunder, "eye", "Buka").clicked() {
                                                            let _ = open::that_detached(f);
                                                        }
                                                    });
                                                });
                                            });
                                        }
                                        if h.file.len() > 12 {
                                            pemisah(ui);
                                            egui::Frame::default().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                                                ui.label(lembut(format!("… dan {} file lainnya di folder hasil", h.file.len() - 12)));
                                            });
                                        }
                                    });
                                if !h.kode_tak_dikenal.is_empty() {
                                    ui.add_space(10.0);
                                    pesan_judul(
                                        ui,
                                        Nada::Peringatan,
                                        "Ada kode isian yang tidak dikenal",
                                        format!(
                                            "Kode berikut di bentuk lembar tidak terisi: {}. Lihat daftar kode di Pengaturan → Bentuk lembar.",
                                            h.kode_tak_dikenal.iter().map(|k| format!("{{{{{k}}}}}")).collect::<Vec<_>>().join(", ")
                                        ),
                                    );
                                }
                            });
                        }
                    }
                    if self.gulir_hasil {
                        ui.scroll_to_cursor(Some(Align::BOTTOM));
                        self.gulir_hasil = false;
                    }
                });
            });
        });
        self.jalankan(aksi.get());
    }

    // ------------------------------------------------------------ Pengaturan
    fn ui_pengaturan(&mut self, ui: &mut egui::Ui) {
        let tahun_unduh = self.data.as_ref().and_then(|d| d.tanggal_unduh).map(tahun_ajaran_dari_tanggal);
        let data_sekolah = self.data.as_ref().map(|d| (d.sekolah.clone(), d.kabupaten.clone(), d.provinsi.clone()));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::default().inner_margin(Margin::same(28)).show(ui, |ui| {
                tengah_maks(ui, 900.0, |ui| {
                    let mut tab = self.tab_pengaturan;
                    tab_garis(
                        ui,
                        &mut tab,
                        &[
                            (TabPengaturan::TahunAjaran, "calendar-mark", "Tahun ajaran"),
                            (TabPengaturan::Sekolah, "buildings", "Data sekolah"),
                            (TabPengaturan::Otomatis, "tuning-2", "Isian otomatis"),
                            (TabPengaturan::Lembar, "document-text", "Bentuk lembar"),
                            (TabPengaturan::Cadangan, "shield-check", "Cadangan data"),
                            (TabPengaturan::Pembaruan, "download-minimalistic", "Pembaruan"),
                        ],
                    );
                    if tab != self.tab_pengaturan {
                        self.tab_pengaturan = tab;
                        self.konfirmasi_hapus = false;
                    }
                    ui.add_space(10.0);
                    match self.tab_pengaturan {
                        TabPengaturan::TahunAjaran => self.atur_tahun(ui, tahun_unduh),
                        TabPengaturan::Sekolah => self.atur_sekolah(ui, data_sekolah),
                        TabPengaturan::Otomatis => self.atur_otomatis(ui),
                        TabPengaturan::Lembar => self.atur_lembar(ui),
                        TabPengaturan::Pembaruan => self.atur_pembaruan(ui),
                        TabPengaturan::Cadangan => self.atur_cadangan(ui),
                    }
                });
            });
        });
    }

    fn atur_tahun(&mut self, ui: &mut egui::Ui, tahun_unduh: Option<i32>) {
        let p = &mut self.simpan.pengaturan;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Tahun ajaran dasar", "Tahun ajaran yang dipakai sebagai patokan semua kelompok", |_| {});
            ui.add_space(12.0);
            let mut otomatis = p.tahun_ajaran_otomatis;
            if segmen(ui, &mut otomatis, &[(true, "Otomatis dari file Excel".into()), (false, "Atur sendiri".into())]) {
                p.tahun_ajaran_otomatis = otomatis;
                if !otomatis {
                    if let Some(t) = tahun_unduh {
                        p.tahun_ajaran_dasar = t;
                    }
                }
            }
            ui.add_space(8.0);
            let dasar = if p.tahun_ajaran_otomatis { tahun_unduh.unwrap_or(p.tahun_ajaran_dasar) } else { p.tahun_ajaran_dasar };
            ui.horizontal(|ui| {
                if !p.tahun_ajaran_otomatis && tombol_ikon(ui, "alt-arrow-left", "Mundur satu tahun").clicked() {
                    p.tahun_ajaran_dasar -= 1;
                }
                ui.label(tebal(teks_tahun_ajaran(dasar), 24.0));
                if !p.tahun_ajaran_otomatis && tombol_ikon(ui, "alt-arrow-right", "Maju satu tahun").clicked() {
                    p.tahun_ajaran_dasar += 1;
                }
            });
            if p.tahun_ajaran_otomatis {
                ui.label(lembut(match tahun_unduh {
                    Some(_) => "Dihitung dari tanggal unduh Excel (Juli–Desember = tahun itu/berikutnya). Untuk tahun ajaran baru, cukup pakai Excel terbaru.",
                    None => "Tanggal unduh tidak ada di Excel, jadi dipakai tahun ini.",
                }));
            }
        });
        ui.add_space(12.0);
        kartu(ui, |ui| {
            kepala_kartu(ui, "Tahun ajaran tiap kelompok", "Kelompok B biasanya masuk setahun lebih dulu, jadi memakai tahun ajaran sebelumnya", |_| {});
            ui.add_space(10.0);
            let dasar = if p.tahun_ajaran_otomatis { tahun_unduh.unwrap_or(p.tahun_ajaran_dasar) } else { p.tahun_ajaran_dasar };
            let mut hapus = None;
            for (i, k) in p.kelompok.iter_mut().enumerate() {
                let (w, l) = warna_kelompok(&k.nama);
                egui::Frame::default()
                    .fill(PERMUKAAN)
                    .stroke(Stroke::new(1.0, GARIS))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0, w);
                            ui.label(sedang("Kelompok", 13.0));
                            ui.add(TextEdit::singleline(&mut k.nama).desired_width(36.0).margin(Margin::symmetric(8, 5)).font(huruf(FONT_SEMI, 13.0)));
                            ui.label(teks("memakai", 13.0));
                            let teks_s = |s: i32| match s {
                                0 => "tahun ajaran ini".to_string(),
                                -1 => "1 tahun sebelumnya".to_string(),
                                x if x < 0 => format!("{} tahun sebelumnya", -x),
                                1 => "1 tahun sesudahnya".to_string(),
                                x => format!("{x} tahun sesudahnya"),
                            };
                            egui::ComboBox::from_id_salt(("selisih", i)).selected_text(teks_s(k.selisih)).width(170.0).show_ui(ui, |ui| {
                                for s in [0, -1, -2, -3, 1] {
                                    ui.selectable_value(&mut k.selisih, s, teks_s(s));
                                }
                            });
                            ikon(ui, "alt-arrow-right", TEKS_PUDAR, 15.0);
                            lencana(ui, &teks_tahun_ajaran(dasar + k.selisih), w, l);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(egui::Button::image(gambar_ikon("trash-bin-minimalistic", BAHAYA, 17.0)).frame(false)).on_hover_text("Hapus kelompok ini").clicked() {
                                    hapus = Some(i);
                                }
                            });
                        });
                    });
                ui.add_space(2.0);
            }
            if let Some(i) = hapus {
                p.kelompok.remove(i);
            }
            if tombol(ui, JenisTombol::Sekunder, "add-circle", "Tambah kelompok").clicked() {
                let nama = ((b'A' + p.kelompok.len() as u8) as char).to_string();
                p.kelompok.push(AturanKelompok { nama, selisih: 0 });
            }
        });
        ui.add_space(12.0);
        kartu(ui, |ui| {
            kepala_kartu(ui, "Tanggal diterima", "Tanggal dan bulan anak mulai masuk. Tahunnya mengikuti tahun ajaran kelompok.", |_| {});
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut p.tanggal_diterima).hint_text("contoh: 15 Juli").desired_width(200.0).margin(Margin::symmetric(10, 7)));
                let dasar = if p.tahun_ajaran_otomatis { tahun_unduh.unwrap_or(p.tahun_ajaran_dasar) } else { p.tahun_ajaran_dasar };
                if !p.tanggal_diterima.trim().is_empty() {
                    for k in &p.kelompok {
                        let (w, l) = warna_kelompok(&k.nama);
                        lencana(ui, &format!("{}: {} {}", k.nama, p.tanggal_diterima.trim(), dasar + k.selisih), w, l);
                    }
                }
            });
        });
    }

    fn atur_sekolah(&mut self, ui: &mut egui::Ui, dari_excel: Option<(String, String, String)>) {
        let p = &mut self.simpan.pengaturan;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Data sekolah", "Biarkan kosong untuk memakai data dari file Excel (tulisan abu-abu)", |_| {});
            ui.add_space(12.0);
            let (s0, k0, p0) = dari_excel.unwrap_or_default();
            for (label, nilai, hint) in [
                ("Nama sekolah", &mut p.nama_sekolah, s0.as_str()),
                ("Kabupaten", &mut p.kabupaten, k0.as_str()),
                ("Provinsi", &mut p.provinsi, p0.as_str()),
                ("Kode pos (jika di Excel kosong)", &mut p.kode_pos, "contoh: 74161"),
            ] {
                label_isian(ui, label, "");
                isian_teks(ui, nilai, hint);
                ui.add_space(6.0);
            }
        });
    }

    fn atur_otomatis(&mut self, ui: &mut egui::Ui) {
        use crate::isian::{ModeNomorUrut, grup_nomor};
        // Ringkasan nomor urut per grup, mis. "Kelompok A · 2024/2025: 1–73".
        let ringkas: Vec<String> = match &self.data {
            Some(d) => {
                let p = &self.simpan.pengaturan;
                let dasar = tahun_dasar(p, Some(d));
                let mut grup: BTreeMap<(String, i32), usize> = BTreeMap::new();
                for s in &d.siswa {
                    if let Some(g) = grup_nomor(p, dasar, s) {
                        *grup.entry(g).or_default() += 1;
                    }
                }
                let nama = if p.nomor_urut == ModeNomorUrut::PerRombel { "Rombel" } else { "Kelompok" };
                grup.into_iter()
                    .map(|((k, t), n)| format!("{nama} {}  ·  TA {}  :  nomor 1 – {n}", if k.is_empty() { "-" } else { &k }, teks_tahun_ajaran(t)))
                    .collect()
            }
            None => Vec::new(),
        };
        let p = &mut self.simpan.pengaturan;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Nomor urut", "Nomor di kotak \"No. Urut\" pada lembar", |_| {});
            ui.add_space(10.0);
            for (m, ik, j, ket, saran) in [
                (ModeNomorUrut::PerKelompok, "folder-with-files", "Per kelompok & tahun ajaran", "Setiap kelompok (A, B, C, ...) mulai dari 1, urut abjad nama. Rapi untuk arsip per kelompok.", Some("Disarankan")),
                (ModeNomorUrut::PerRombel, "layers-minimalistic", "Per rombel & tahun ajaran", "Setiap rombel (A1, A2, B1, ...) mulai dari 1, urut abjad nama.", None),
                (ModeNomorUrut::IkutiExcel, "file-text", "Ikuti kolom \"No\" di Excel", "Nomor apa adanya dari file Dapodik (berurutan untuk seluruh sekolah).", None),
            ] {
                if pilihan_radio(ui, p.nomor_urut == m, ik, j, ket, saran) {
                    p.nomor_urut = m;
                }
                ui.add_space(2.0);
            }
            if !ringkas.is_empty() {
                ui.add_space(8.0);
                egui::Frame::default()
                    .fill(PERMUKAAN)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for r in &ringkas {
                            ui.label(sedang(r, 13.0));
                        }
                        ui.add_space(2.0);
                        ui.label(lembut("Kelompok, rombel, atau tahun ajaran baru di file Excel otomatis ikut dinomori. Lembar juga dicetak sesuai urutan ini.").size(12.0));
                    });
            }
        });
        ui.add_space(12.0);
        kartu(ui, |ui| {
            kepala_kartu(ui, "Isian otomatis", "Nilai ini diisikan ke lembar semua anak", |_| {});
            ui.add_space(12.0);
            for (label, nilai, ket) in [
                ("Kewarganegaraan", &mut p.kewarganegaraan, "Untuk anak, ayah, dan ibu"),
                ("Bahasa sehari-hari di rumah", &mut p.bahasa, ""),
                ("Isian kosong ditulis sebagai", &mut p.isi_kosong, "Biasanya tanda strip (-)"),
            ] {
                label_isian(ui, label, ket);
                isian_teks(ui, nilai, "");
                ui.add_space(6.0);
            }
        });
        ui.add_space(12.0);
        let n = self.simpan.ubahan.values().map(|u| u.len()).sum::<usize>();
        egui::Frame::default()
            .fill(KARTU)
            .stroke(Stroke::new(1.0, BAHAYA_GARIS))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                kepala_kartu(ui, "Atur ulang", "Tindakan ini tidak bisa dibatalkan", |_| {});
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(sedang("Hapus semua isian yang diketik", 13.5));
                        ui.label(lembut(format!("Saat ini ada {n} isian manual (nama panggilan, imunisasi, perbaikan data, dll).")));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.konfirmasi_hapus {
                            if ui.add_enabled_ui(n > 0, |ui| tombol(ui, JenisTombol::Bahaya, "trash-bin-minimalistic", "Hapus isian")).inner.clicked() {
                                self.konfirmasi_hapus = true;
                            }
                        } else {
                            if tombol(ui, JenisTombol::Sekunder, "", "Batal").clicked() {
                                self.konfirmasi_hapus = false;
                            }
                            if tombol(ui, JenisTombol::Bahaya, "trash-bin-minimalistic", "Ya, hapus semua").clicked() {
                                self.simpan.ubahan.clear();
                                self.konfirmasi_hapus = false;
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                pemisah(ui);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(sedang("Kembalikan pengaturan awal", 13.5));
                        ui.label(lembut("Tahun ajaran, data sekolah, dan bentuk lembar kembali seperti semula."));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tombol(ui, JenisTombol::Sekunder, "restart", "Kembalikan").clicked() {
                            let folder = self.simpan.pengaturan.folder_hasil.clone();
                            self.simpan.pengaturan = Pengaturan::default();
                            self.simpan.pengaturan.folder_hasil = folder;
                        }
                    });
                });
            });
    }

    fn atur_pembaruan(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut pasang: Option<PathBuf> = None;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Pembaruan aplikasi", "Versi baru diunduh dan dipasang langsung dari aplikasi", |_| {});
            ui.add_space(10.0);
            baris_info(ui, "Versi terpasang", pembaruan::VERSI, 130.0);
            ui.add_space(8.0);
            let p = &mut self.pembaruan;
            match &p.keadaan {
                Keadaan::Diam => {
                    if !pembaruan::repo_siap() {
                        pesan(ui, Nada::Peringatan, "Alamat GitHub untuk pembaruan belum diatur pada aplikasi ini.");
                        ui.add_space(8.0);
                    }
                }
                Keadaan::Memeriksa => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(sedang("Memeriksa versi terbaru…", 13.5));
                    });
                    ui.add_space(8.0);
                }
                Keadaan::Terbaru => {
                    pesan(ui, Nada::Sukses, "Aplikasi sudah versi terbaru.");
                    ui.add_space(8.0);
                }
                Keadaan::Gagal(e) => {
                    pesan_judul(ui, Nada::Bahaya, "Belum berhasil", e.clone());
                    ui.add_space(8.0);
                }
                Keadaan::Ada(r) | Keadaan::Mengunduh(r) | Keadaan::Siap(r, _) => {
                    egui::Frame::default()
                        .fill(PERMUKAAN)
                        .stroke(Stroke::new(1.0, GARIS))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(tebal(&r.judul, 15.0));
                                lencana(ui, &format!("v{}", r.versi), PRIMER, PRIMER_MUDA);
                            });
                            let mb = r.ukuran as f32 / 1_048_576.0;
                            ui.label(lembut(format!("Terbit {}  ·  {:.1} MB", r.tanggal, mb)).size(12.5));
                            if !r.catatan.is_empty() {
                                ui.add_space(6.0);
                                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                    ui.label(teks(&r.catatan, 13.0).color(TEKS_SEDANG));
                                });
                            }
                        });
                    ui.add_space(10.0);
                }
            }
            let p = &mut self.pembaruan;
            match &p.keadaan {
                Keadaan::Ada(_) => {
                    ui.horizontal(|ui| {
                        if tombol(ui, JenisTombol::Utama, "download-minimalistic", "Unduh & Siapkan").clicked() {
                            p.unduh(&ctx);
                        }
                        if tombol(ui, JenisTombol::Sekunder, "", "Nanti saja").clicked() {
                            p.batal();
                        }
                    });
                }
                Keadaan::Mengunduh(_) => {
                    let k = p.kemajuan();
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                    cat_kemajuan(ui.painter(), rect, k, PRIMER);
                    ui.add_space(4.0);
                    ui.label(lembut(if k >= 0.999 { "Memeriksa & menyiapkan…".to_string() } else { format!("Mengunduh… {:.0}%", k * 100.0) }));
                }
                Keadaan::Siap(_, app) => {
                    pesan(ui, Nada::Sukses, "Versi baru sudah diunduh dan diperiksa. Aplikasi akan ditutup sebentar lalu terbuka lagi.");
                    ui.add_space(8.0);
                    if tombol(ui, JenisTombol::Utama, "restart", "Mulai Ulang & Pasang").clicked() {
                        pasang = Some(app.clone());
                    }
                }
                _ => {
                    let sibuk = p.sibuk() || !pembaruan::repo_siap();
                    if ui.add_enabled_ui(!sibuk, |ui| tombol(ui, JenisTombol::Sekunder, "restart", "Periksa Pembaruan")).inner.clicked() {
                        p.periksa(&ctx, false);
                    }
                }
            }
            ui.add_space(12.0);
            ui.checkbox(&mut self.simpan.pengaturan.cek_pembaruan, sedang("Periksa pembaruan setiap aplikasi dibuka", 13.0));
            ui.add_space(4.0);
            ui.label(lembut("Yang dikirim ke GitHub hanya pertanyaan \"versi terbaru apa\". Data anak dan sekolah tidak pernah dikirim.").size(12.0));
        });
        if let Some(app) = pasang {
            match pembaruan::pasang(&app) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.pembaruan.keadaan = Keadaan::Gagal(e),
            }
        }
    }

    /// Jumlah sel yang diubah dan belum disimpan, untuk anak yang ada di file yang dibuka.
    fn jumlah_ubahan_excel(&self) -> usize {
        let Some(d) = &self.data else { return 0 };
        d.siswa.iter().filter_map(|s| self.simpan.ubahan_excel.get(&s.id())).map(|u| u.len()).sum()
    }

    /// Ubah satu sel Excel di aplikasi (belum ditulis ke file).
    fn ubah_sel_excel(&mut self, id: &str, kunci: &str, baru: String) {
        let Some(d) = &mut self.data else { return };
        let Some(s) = d.siswa.iter_mut().find(|s| s.id() == id) else { return };
        let sekarang = s.kolom.get(kunci).cloned().unwrap_or_default();
        let peta = self.simpan.ubahan_excel.entry(id.to_string()).or_default();
        let asli = peta.get(kunci).map(|u| u.asli.clone()).unwrap_or(sekarang);
        if baru.trim() == asli.trim() {
            peta.remove(kunci);
        } else {
            peta.insert(kunci.to_string(), crate::excel::UbahSel { asli: asli.clone(), baru: baru.clone() });
        }
        if peta.is_empty() {
            self.simpan.ubahan_excel.remove(id);
        }
        let nilai = if baru.trim() == asli.trim() { asli } else { baru };
        s.kolom.insert(kunci.to_string(), nilai.clone());
        for (baku, sumber) in &d.peta_aktif {
            if sumber == kunci {
                s.kolom.insert(baku.clone(), nilai.clone());
            }
        }
        self.pratinjau = None;
    }

    fn batalkan_ubahan_excel(&mut self) {
        let Some(d) = &self.data else { return };
        let ada: Vec<String> = d.siswa.iter().map(|s| s.id()).collect();
        for id in ada {
            if let Some(u) = self.simpan.ubahan_excel.get(&id).cloned() {
                for (k, ub) in u {
                    self.ubah_sel_excel(&id, &k, ub.asli);
                }
            }
        }
        self.toast_baru("Perubahan dibatalkan", Nada::Info);
    }

    fn simpan_ke_excel(&mut self) {
        let Some(d) = &self.data else { return };
        let mut sel = Vec::new();
        let mut tersimpan: Vec<String> = Vec::new();
        let waktu = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let file = Path::new(&self.simpan.file_excel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut catatan: Vec<crate::riwayat::Catatan> = Vec::new();
        for s in &d.siswa {
            let id = s.id();
            let Some(u) = self.simpan.ubahan_excel.get(&id) else { continue };
            for (k, ub) in u {
                if let Some(&kolom) = d.sel_kolom.get(k) {
                    sel.push(crate::tulis_excel::Sel { baris: s.baris, kolom, nilai: ub.baru.clone() });
                    catatan.push(crate::riwayat::Catatan {
                        waktu: waktu.clone(),
                        file: file.clone(),
                        id: id.clone(),
                        nama: s.nama(),
                        kolom: d.kolom.iter().find(|c| c.kunci == *k).map(|c| c.label.clone()).unwrap_or_else(|| k.clone()),
                        kunci: k.clone(),
                        lama: ub.asli.clone(),
                        baru: ub.baru.clone(),
                        salinan: String::new(),
                    });
                }
            }
            tersimpan.push(id);
        }
        if sel.is_empty() {
            return self.toast_baru("Tidak ada perubahan untuk disimpan", Nada::Info);
        }
        let folder = crate::foto::folder().parent().map(|p| p.join("salinan-excel")).unwrap_or_else(|| PathBuf::from("salinan-excel"));
        let path = PathBuf::from(&self.simpan.file_excel);
        match crate::tulis_excel::simpan(&path, &d.lembar, &sel, &folder) {
            Ok(salinan) => {
                for c in &mut catatan {
                    c.salinan = salinan.to_string_lossy().into_owned();
                }
                if let Err(e) = crate::riwayat::tambah(catatan) {
                    self.toast_baru(e, Nada::Peringatan);
                }
                self.riwayat_cache = None;
                for id in &tersimpan {
                    self.simpan.ubahan_excel.remove(id);
                }
                let n = sel.len();
                if self.baca_ulang_excel() {
                    self.toast_baru(format!("{n} perubahan disimpan ke file Excel. Salinan file lama tetap disimpan."), Nada::Sukses);
                }
            }
            Err(e) => self.toast_baru(e, Nada::Bahaya),
        }
    }

    fn ui_dialog_simpan_excel(&mut self, ctx: &egui::Context) {
        const KATA: &str = "KONFIRMASI";
        let Some(ketik) = self.konfirmasi_excel.as_mut() else { return };
        let Some(d) = &self.data else {
            self.konfirmasi_excel = None;
            return;
        };
        // Daftar perubahan: (nama anak, judul kolom, lama, baru).
        let mut daftar: Vec<(String, String, String, String)> = Vec::new();
        for s in &d.siswa {
            let Some(u) = self.simpan.ubahan_excel.get(&s.id()) else { continue };
            for (k, ub) in u {
                let judul = d.kolom.iter().find(|c| c.kunci == *k).map(|c| c.label.clone()).unwrap_or_else(|| k.clone());
                daftar.push((s.nama(), judul, ub.asli.clone(), ub.baru.clone()));
            }
        }
        let nama_file = Path::new(&self.simpan.file_excel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut aksi: Option<bool> = None;
        let r = egui::Modal::new(egui::Id::unique("dialog_simpan_excel"))
            .frame(egui::Frame::default().fill(KARTU).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    ikon_kotak(ui, "file-check", PERINGATAN, PERINGATAN_MUDA, 42.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(tebal("Simpan perubahan ke file Excel?", 18.0));
                        ui.label(lembut(format!("{} perubahan akan ditulis langsung ke file ini", daftar.len())));
                    });
                });
                ui.add_space(12.0);
                baris_info(ui, "File", &nama_file, 60.0);
                ui.add_space(6.0);
                egui::Frame::default()
                    .fill(PERMUKAAN)
                    .stroke(Stroke::new(1.0, GARIS))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            for (nama, kolom, lama, baru) in &daftar {
                                let kosong = |v: &str| if v.trim().is_empty() { "(kosong)".to_string() } else { v.to_string() };
                                ui.label(semi(format!("{nama}  ·  {kolom}"), 12.5));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(teks(kosong(lama), 12.5).color(TEKS_LEMBUT).strikethrough());
                                    ui.label(teks("→", 12.5).color(TEKS_LEMBUT));
                                    ui.label(teks(kosong(baru), 12.5).color(PRIMER));
                                });
                                ui.add_space(4.0);
                            }
                        });
                    });
                ui.add_space(10.0);
                pesan(ui, Nada::Peringatan, "File Excel ini akan ditimpa (Save, bukan Save As). Salinan file sebelum diubah tetap disimpan otomatis di folder data aplikasi.");
                ui.add_space(12.0);
                ui.label(teks(format!("Ketik {KATA} untuk melanjutkan"), 13.0).color(TEKS_SEDANG));
                ui.add_space(4.0);
                let r = ui.add(TextEdit::singleline(ketik).hint_text(KATA).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
                if r.gained_focus() || ui.memory(|m| m.focused().is_none()) {
                    r.request_focus();
                }
                let cocok = ketik.trim() == KATA;
                if !ketik.is_empty() && !cocok {
                    ui.label(teks(format!("Harus persis: {KATA} (huruf besar semua)"), 11.5).color(BAHAYA));
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let simpan = ui.add_enabled_ui(cocok, |ui| tombol(ui, JenisTombol::Utama, "file-check", "Simpan ke Excel")).inner;
                    if simpan.clicked() || (cocok && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                        aksi = Some(true);
                    }
                    if tombol(ui, JenisTombol::Sekunder, "", "Batal").clicked() {
                        aksi = Some(false);
                    }
                });
            });
        if r.should_close() && aksi.is_none() {
            aksi = Some(false);
        }
        match aksi {
            Some(true) => {
                self.konfirmasi_excel = None;
                self.simpan_ke_excel();
            }
            Some(false) => self.konfirmasi_excel = None,
            None => {}
        }
    }

    fn cadangkan(&mut self) {
        let sekolah = self.nama_sekolah();
        let tanggal = chrono::Local::now().format("%Y-%m-%d").to_string();
        let nama = crate::cetak::nama_file_aman(&format!("Cadangan Buku Induk {} {tanggal}.zip", sekolah.trim()));
        let Some(f) = rfd::FileDialog::new().set_title("Simpan cadangan data").set_file_name(nama).add_filter("Cadangan Buku Induk", &["zip"]).save_file() else {
            return;
        };
        let json = match serde_json::to_string(&self.simpan) {
            Ok(j) => j,
            Err(e) => return self.toast_baru(format!("Cadangan gagal dibuat: {e}"), Nada::Bahaya),
        };
        let ket = crate::cadangan::Keterangan {
            dibuat: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            sekolah,
            jumlah_anak_diisi: self.simpan.ubahan.len(),
            ..Default::default()
        };
        let p = &self.simpan.pengaturan;
        let lembar = p.pakai_template_sendiri.then(|| PathBuf::from(&p.template_sendiri));
        match crate::cadangan::simpan(&f, ket, &json, lembar.as_deref()) {
            Ok(n) => {
                self.toast_baru(format!("Cadangan tersimpan ({n} foto)"), Nada::Sukses);
                let _ = open::that_detached(f.parent().unwrap_or(&f));
            }
            Err(e) => self.toast_baru(e, Nada::Bahaya),
        }
    }

    fn pilih_pulihkan(&mut self) {
        let Some(f) = rfd::FileDialog::new().set_title("Pilih file cadangan").add_filter("Cadangan Buku Induk", &["zip"]).pick_file() else {
            return;
        };
        match crate::cadangan::baca(&f) {
            Ok(isi) => self.pulihkan = Some(isi),
            Err(e) => self.toast_baru(e, Nada::Bahaya),
        }
    }

    fn terapkan_pulihkan(&mut self, isi: crate::cadangan::IsiCadangan) {
        let mut baru: Tersimpan = match serde_json::from_str(&isi.data_json) {
            Ok(t) => t,
            Err(e) => return self.toast_baru(format!("Isi cadangan tidak bisa dibaca: {e}"), Nada::Bahaya),
        };
        let n_foto = match crate::cadangan::pulihkan_foto(&isi) {
            Ok(n) => n,
            Err(e) => return self.toast_baru(e, Nada::Bahaya),
        };
        // Lokasi folder/file dari komputer lain belum tentu ada di sini.
        let lama = &self.simpan;
        if !Path::new(&baru.pengaturan.folder_hasil).is_dir() {
            baru.pengaturan.folder_hasil = lama.pengaturan.folder_hasil.clone();
        }
        let galat_riwayat = crate::riwayat::gabung(isi.riwayat.clone()).err();
        match crate::cadangan::pulihkan_lembar(&isi) {
            Some(l) => baru.pengaturan.template_sendiri = l.to_string_lossy().into_owned(),
            None if !Path::new(&baru.pengaturan.template_sendiri).is_file() => baru.pengaturan.pakai_template_sendiri = false,
            None => {}
        }
        if !Path::new(&baru.file_excel).is_file() {
            baru.file_excel = lama.file_excel.clone();
        }
        self.simpan = baru;
        self.riwayat_cache = None;
        if let Some(e) = galat_riwayat {
            self.toast_baru(e, Nada::Peringatan);
        }
        self.pratinjau = None;
        self.template_cache = None;
        self.kode_cache = None;
        // Baca ulang Excel dengan pengaturan (peta kolom) dari cadangan.
        let excel = PathBuf::from(&self.simpan.file_excel);
        if excel.is_file() {
            self.muat_excel(excel);
        }
        let saran = if self.data.is_none() { " Masukkan file Excel Dapodik untuk melihat datanya." } else { "" };
        self.toast_baru(format!("Data dipulihkan: {n_foto} foto, isian {} anak.{saran}", self.simpan.ubahan.len()), Nada::Sukses);
    }

    fn atur_cadangan(&mut self, ui: &mut egui::Ui) {
        let n_foto = std::fs::read_dir(crate::foto::folder())
            .map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".jpg")).count())
            .unwrap_or(0);
        let n_anak = self.simpan.ubahan.len();
        let n_riwayat = self.riwayat().len();
        let mut aksi: Option<bool> = None;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Cadangkan data", "Simpan semua data aplikasi ke satu file, mis. di flashdisk", |_| {});
            ui.add_space(10.0);
            baris_info(ui, "Pas foto", &format!("{n_foto} foto"), 150.0);
            baris_info(ui, "Isian manual", &format!("{n_anak} anak (golongan darah, imunisasi, dll.)"), 150.0);
            baris_info(ui, "Pengaturan", "Tahun ajaran, kelompok, nomor urut, data sekolah, cocokkan kolom", 150.0);
            if self.simpan.pengaturan.pakai_template_sendiri {
                baris_info(ui, "Bentuk lembar", "Ikut dicadangkan", 150.0);
            }
            baris_info(ui, "Riwayat perubahan", &format!("{n_riwayat} catatan"), 150.0);
            ui.add_space(10.0);
            if tombol(ui, JenisTombol::Utama, "download-minimalistic", "Simpan Cadangan").clicked() {
                aksi = Some(true);
            }
            ui.add_space(8.0);
            ui.label(lembut("File Excel Dapodik tidak ikut dicadangkan; simpan file aslinya sendiri. File cadangan berisi data pribadi anak, simpan di tempat yang aman.").size(12.0));
        });
        ui.add_space(12.0);
        kartu(ui, |ui| {
            kepala_kartu(ui, "Pulihkan data", "Kembalikan data dari file cadangan, mis. di komputer baru", |_| {});
            ui.add_space(10.0);
            ui.label(teks("Pengaturan dan isian manual di komputer ini akan diganti dengan isi cadangan. Foto dari cadangan ditambahkan (foto anak yang sama ditimpa).", 13.0).color(TEKS_SEDANG));
            ui.add_space(10.0);
            if tombol(ui, JenisTombol::Sekunder, "upload-minimalistic", "Pilih File Cadangan").clicked() {
                aksi = Some(false);
            }
        });
        match aksi {
            Some(true) => self.cadangkan(),
            Some(false) => self.pilih_pulihkan(),
            None => {}
        }
    }

    fn ui_dialog_pulihkan(&mut self, ctx: &egui::Context) {
        let Some(isi) = &self.pulihkan else { return };
        let k = &isi.keterangan;
        let mut aksi: Option<bool> = None;
        let r = egui::Modal::new(egui::Id::unique("dialog_pulihkan"))
            .frame(egui::Frame::default().fill(KARTU).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.horizontal(|ui| {
                    ikon_kotak(ui, "shield-check", PERINGATAN, PERINGATAN_MUDA, 42.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(tebal("Pulihkan data?", 18.0));
                        ui.label(lembut("Periksa isi cadangan sebelum dipulihkan"));
                    });
                });
                ui.add_space(14.0);
                egui::Frame::default()
                    .fill(PERMUKAAN)
                    .stroke(Stroke::new(1.0, GARIS))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        baris_info(ui, "Sekolah", if k.sekolah.is_empty() { "-" } else { &k.sekolah }, 120.0);
                        baris_info(ui, "Dibuat", &k.dibuat, 120.0);
                        baris_info(ui, "Pas foto", &format!("{} foto", isi.foto.len()), 120.0);
                        baris_info(ui, "Isian manual", &format!("{} anak", k.jumlah_anak_diisi), 120.0);
                        baris_info(ui, "Riwayat", &format!("{} catatan", isi.riwayat.len()), 120.0);
                        baris_info(ui, "Versi aplikasi", &k.versi, 120.0);
                    });
                ui.add_space(10.0);
                pesan(ui, Nada::Peringatan, "Pengaturan dan isian manual di komputer ini akan diganti. Cadangkan dulu data di komputer ini jika masih diperlukan.");
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if tombol(ui, JenisTombol::Utama, "restart", "Pulihkan").clicked() {
                        aksi = Some(true);
                    }
                    if tombol(ui, JenisTombol::Sekunder, "", "Batal").clicked() {
                        aksi = Some(false);
                    }
                });
            });
        if r.should_close() && aksi.is_none() {
            aksi = Some(false);
        }
        match aksi {
            Some(true) => {
                if let Some(isi) = self.pulihkan.take() {
                    self.terapkan_pulihkan(isi);
                }
            }
            Some(false) => self.pulihkan = None,
            None => {}
        }
    }

    fn atur_lembar(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.simpan.pengaturan;
        let mut pesan_baru: Option<(bool, String)> = None;
        kartu(ui, |ui| {
            kepala_kartu(ui, "Bentuk lembar", "Tampilan lembar buku induk yang dicetak", |_| {});
            ui.add_space(10.0);
            if pilihan_radio(ui, !p.pakai_template_sendiri, "document-text", "Bentuk bawaan aplikasi", "Siap pakai: 2 halaman per anak, lengkap dengan kotak pas foto 3x4.", None) {
                p.pakai_template_sendiri = false;
            }
            ui.add_space(2.0);
            if pilihan_radio(ui, p.pakai_template_sendiri, "pen-2", "Bentuk sendiri dari Word", "Pakai file Word (.docx) buatan sendiri yang berisi kode isian seperti {{nama}}.", None) {
                p.pakai_template_sendiri = true;
            }
            ui.add_space(8.0);
            if !p.pakai_template_sendiri {
                ui.horizontal(|ui| {
                    ui.label(teks("Ukuran kertas", 13.0).color(TEKS_LEMBUT));
                    segmen(ui, &mut p.kertas, &[(Kertas::A4, "A4".into()), (Kertas::F4, "F4 / Folio".into())]);
                });
            } else {
                let nama = if p.template_sendiri.is_empty() { "(belum dipilih)".to_string() } else { p.template_sendiri.clone() };
                baris_info(ui, "File dipakai", &nama, 100.0);
            }
        });
        ui.add_space(12.0);
        kartu(ui, |ui| {
            kepala_kartu(ui, "Membuat bentuk sendiri", "Untuk mengubah font, logo, atau tata letak", |_| {});
            ui.add_space(10.0);
            for (i, (judul, ket)) in [
                ("Simpan bentuk bawaan ke Word", "Jadi titik awal yang sudah berisi semua kode isian."),
                ("Ubah di Microsoft Word", "Atur tampilan sesuka hati. Biarkan kode seperti {{nama}} di tempat isian."),
                ("Pilih file itu di sini", "Aplikasi memeriksa kode isiannya, lalu memakainya untuk mencetak."),
            ]
            .into_iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 12.0, PRIMER_MUDA);
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), huruf(FONT_SEMI, 12.0), PRIMER);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(sedang(judul, 13.5));
                        ui.label(lembut(ket).size(12.5));
                    });
                });
                ui.add_space(4.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if tombol(ui, JenisTombol::Sekunder, "download-minimalistic", "Simpan bentuk bawaan").clicked() {
                    if let Some(f) = rfd::FileDialog::new()
                        .set_file_name("Bentuk Lembar Buku Induk.docx")
                        .add_filter("Dokumen Word", &["docx"])
                        .save_file()
                    {
                        pesan_baru = Some(match std::fs::write(&f, template_bawaan(p.kertas)) {
                            Ok(_) => {
                                let _ = open::that_detached(&f);
                                (true, "Tersimpan dan dibuka di Word. Setelah diubah, simpan lalu pilih dengan tombol \"Pilih bentuk sendiri\".".to_string())
                            }
                            Err(e) => (false, format!("Gagal menyimpan: {e}")),
                        });
                    }
                }
                if tombol(ui, JenisTombol::Utama, "upload-minimalistic", "Pilih bentuk sendiri (.docx)").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Dokumen Word", &["docx"]).pick_file() {
                        p.template_sendiri = f.to_string_lossy().to_string();
                        p.pakai_template_sendiri = true;
                        pesan_baru = Some(match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| kode_di_template(&b)) {
                            Ok(kode) => {
                                let mut dikenal: HashSet<&str> = DAFTAR_ISIAN.iter().map(|d| d.kode).collect();
                                dikenal.insert(crate::isian::KODE_FOTO);
                                let salah: Vec<_> = kode.iter().filter(|k| !dikenal.contains(k.as_str())).cloned().collect();
                                if kode.is_empty() {
                                    (false, "File ini belum berisi kode isian seperti {{nama}}.".into())
                                } else if salah.is_empty() {
                                    (true, format!("Siap dipakai: {} kode isian dikenali.", kode.len()))
                                } else {
                                    (false, format!("Ada kode yang tidak dikenal: {}", salah.join(", ")))
                                }
                            }
                            Err(e) => (false, format!("File tidak bisa dibaca: {e}")),
                        });
                    }
                }
            });
            if let Some((ok, m)) = pesan_baru.as_ref().or(self.pesan_pengaturan.as_ref()) {
                ui.add_space(6.0);
                pesan(ui, if *ok { Nada::Sukses } else { Nada::Peringatan }, m.clone());
            }
        });
        if pesan_baru.is_some() {
            self.pesan_pengaturan = pesan_baru;
        }
        ui.add_space(12.0);
        kartu(ui, |ui| {
            egui::CollapsingHeader::new(semi("Daftar kode isian", 14.5)).id_salt("daftar_kode").show(ui, |ui| {
                ui.label(lembut("Ketik kode ini di Word pada tempat isian. Klik kode untuk menyalin."));
                ui.add_space(4.0);
                egui::Grid::new("kode").num_columns(2).striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                    for (kode_d, label_d) in DAFTAR_ISIAN.iter().map(|d| (d.kode, d.label)).chain([(crate::isian::KODE_FOTO, "Pas foto anak (3 x 4) — taruh di paragraf sendiri")]) {
                        let d = crate::isian::DefIsian { kode: kode_d, label: label_d, bagian: "" };
                        let kode = format!("{{{{{}}}}}", d.kode);
                        if ui
                            .add(egui::Button::new(egui::RichText::new(&kode).monospace().color(PRIMER)).frame(false))
                            .on_hover_text("Klik untuk menyalin")
                            .clicked()
                        {
                            ui.ctx().copy_text(kode.clone());
                        }
                        ui.label(teks(d.label, 13.0).color(TEKS_LEMBUT));
                        ui.end_row();
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------ Bantuan
    fn riwayat(&mut self) -> &Vec<crate::riwayat::Catatan> {
        self.riwayat_cache.get_or_insert_with(crate::riwayat::baca)
    }

    fn ekspor_riwayat(&mut self, daftar: &[crate::riwayat::Catatan]) {
        let nama = format!("Riwayat perubahan Buku Induk {}.csv", chrono::Local::now().format("%Y-%m-%d"));
        let Some(f) = rfd::FileDialog::new().set_title("Simpan riwayat perubahan").set_file_name(nama).add_filter("CSV (Excel)", &["csv"]).save_file() else {
            return;
        };
        match std::fs::write(&f, crate::riwayat::ke_csv(daftar)) {
            Ok(_) => {
                self.toast_baru(format!("Riwayat disimpan ({} baris)", daftar.len()), Nada::Sukses);
                let _ = open::that_detached(&f);
            }
            Err(e) => self.toast_baru(format!("Riwayat gagal disimpan: {e}"), Nada::Bahaya),
        }
    }

    /// Bisakah catatan riwayat dikembalikan pada file yang sedang dibuka?
    /// Ok(kunci kolom) atau Err(alasan).
    fn cek_kembalikan(&self, c: &crate::riwayat::Catatan) -> Result<String, &'static str> {
        let d = self.data.as_ref().ok_or("Buka file Excel dulu")?;
        let s = d.siswa.iter().find(|s| s.id() == c.id).ok_or("Anak ini tidak ada di file yang sedang dibuka")?;
        let kunci = if !c.kunci.is_empty() && d.sel_kolom.contains_key(&c.kunci) {
            c.kunci.clone()
        } else {
            d.kolom.iter().find(|k| k.label == c.kolom).map(|k| k.kunci.clone()).ok_or("Kolom ini tidak ada di file yang sedang dibuka")?
        };
        if s.kolom_terkunci(&kunci) {
            return Err("Kolom pengenal tidak bisa diubah");
        }
        let sekarang = s.kolom.get(&kunci).map(|v| v.trim().to_string()).unwrap_or_default();
        if sekarang == c.lama.trim() {
            return Err("Isinya sudah sama dengan sebelum perubahan");
        }
        Ok(kunci)
    }

    /// Antrekan pengembalian ke nilai sebelum perubahan (belum ditulis ke file).
    fn kembalikan_dari_riwayat(&mut self, daftar: &[crate::riwayat::Catatan]) {
        let mut n = 0;
        // Dari yang terbaru ke terlama, supaya hasil akhirnya nilai paling awal.
        for c in daftar.iter().rev() {
            if let Ok(k) = self.cek_kembalikan(c) {
                self.ubah_sel_excel(&c.id, &k, c.lama.clone());
                n += 1;
            }
        }
        if n == 0 {
            self.toast_baru("Tidak ada yang perlu dikembalikan", Nada::Info);
        } else {
            self.toast_baru(format!("{n} isian dikembalikan. Belum tersimpan: tekan Simpan ke Excel."), Nada::Sukses);
        }
    }

    fn ui_riwayat(&mut self, ui: &mut egui::Ui) {
        let cari = self.cari_riwayat.trim().to_lowercase();
        let semua = self.riwayat().clone();
        let cocok: Vec<crate::riwayat::Catatan> = semua
            .iter()
            .filter(|c| cari.is_empty() || [&c.nama, &c.kolom, &c.file, &c.lama, &c.baru].iter().any(|x| x.to_lowercase().contains(&cari)))
            .cloned()
            .collect();
        // Kelompokkan per kali simpan (waktu + file), terbaru di atas.
        let mut sesi: Vec<(String, String, String, Vec<crate::riwayat::Catatan>)> = Vec::new();
        for c in cocok.iter().rev() {
            match sesi.iter_mut().find(|(w, f, _, _)| *w == c.waktu && *f == c.file) {
                Some(s) => s.3.push(c.clone()),
                None => sesi.push((c.waktu.clone(), c.file.clone(), c.salinan.clone(), vec![c.clone()])),
            }
        }
        let mut ekspor = false;
        let mut buka: Option<PathBuf> = None;
        let mut kembalikan: Option<Vec<crate::riwayat::Catatan>> = None;
        let mut ke_konfirmasi = false;
        let mut batal_semua = false;
        let n_tunda = self.jumlah_ubahan_excel();
        // Status "bisa dikembalikan" setiap catatan, dihitung sebelum menggambar.
        let status: HashMap<usize, Result<String, &'static str>> = sesi
            .iter()
            .flat_map(|x| x.3.iter())
            .map(|c| (c as *const _ as usize, self.cek_kembalikan(c)))
            .collect();
        let bisa = |c: &crate::riwayat::Catatan| status.get(&(c as *const _ as usize)).cloned().unwrap_or(Err(""));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::default().inner_margin(Margin::same(28)).show(ui, |ui| {
                tengah_maks(ui, 900.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.cari_riwayat)
                                .hint_text("Cari nama anak, kolom, atau isi…")
                                .desired_width(320.0)
                                .margin(Margin::symmetric(10, 7)),
                        );
                        ui.label(lembut(format!("{} perubahan  ·  {} kali simpan", cocok.len(), sesi.len())).size(12.5));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add_enabled_ui(!cocok.is_empty(), |ui| tombol(ui, JenisTombol::Sekunder, "download-minimalistic", "Ekspor ke Excel (CSV)")).inner.clicked() {
                                ekspor = true;
                            }
                        });
                    });
                    ui.add_space(14.0);
                    if n_tunda > 0 {
                        egui::Frame::default()
                            .fill(PERINGATAN_MUDA)
                            .stroke(Stroke::new(1.0, PERINGATAN))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(semi(format!("{n_tunda} perubahan belum disimpan ke file Excel"), 13.0));
                                        ui.label(lembut("Termasuk isian yang dikembalikan dari riwayat.").size(12.0));
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if tombol(ui, JenisTombol::Utama, "file-check", "Simpan ke Excel").clicked() {
                                            ke_konfirmasi = true;
                                        }
                                        if tombol(ui, JenisTombol::Sekunder, "", "Batalkan").on_hover_text("Batalkan semua perubahan yang belum disimpan").clicked() {
                                            batal_semua = true;
                                        }
                                    });
                                });
                            });
                        ui.add_space(12.0);
                    }
                    if semua.is_empty() {
                        kartu(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space(20.0);
                                ikon_bulat(ui, "history", PRIMER, PRIMER_MUDA, 52.0);
                                ui.label(semi("Belum ada riwayat", 15.0));
                                ui.label(lembut("Setiap perubahan yang disimpan ke file Excel lewat tab Data Excel akan tercatat di sini."));
                                ui.add_space(20.0);
                            });
                        });
                        return;
                    }
                    if sesi.is_empty() {
                        ui.label(lembut("Tidak ada riwayat yang cocok dengan pencarian."));
                    }
                    for (waktu, file, salinan, isi) in &sesi {
                        kartu(ui, |ui| {
                            ui.horizontal(|ui| {
                                ikon_kotak(ui, "history", PRIMER, PRIMER_MUDA, 36.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(semi(waktu_indonesia(waktu), 14.5));
                                    ui.label(lembut(format!("{file}  ·  {} perubahan", isi.len())).size(12.0));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let n_bisa = isi.iter().filter(|c| bisa(c).is_ok()).count();
                                    let r = ui.add_enabled_ui(n_bisa > 0, |ui| tautan(ui, "restart", &format!("Kembalikan semua ({n_bisa})"))).inner;
                                    let r = if n_bisa > 0 {
                                        r.on_hover_text("Kembalikan semua isian di simpanan ini ke nilai sebelumnya. Belum ditulis ke file sampai Anda menekan Simpan ke Excel.")
                                    } else {
                                        r.on_disabled_hover_text("Tidak ada yang bisa dikembalikan pada file yang sedang dibuka")
                                    };
                                    if r.clicked() {
                                        kembalikan = Some(isi.clone());
                                    }
                                    if !salinan.is_empty() && Path::new(salinan).exists() {
                                        ui.add_space(10.0);
                                        if tautan(ui, "folder-with-files", "File sebelum diubah")
                                            .on_hover_text("Buka folder salinan file Excel sebelum perubahan ini disimpan")
                                            .clicked()
                                        {
                                            buka = Some(PathBuf::from(salinan));
                                        }
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            for (i, c) in isi.iter().enumerate() {
                                if i > 0 {
                                    let y = ui.cursor().top();
                                    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, GARIS_LEMBUT));
                                    ui.add_space(2.0);
                                }
                                let kosong = |v: &str| if v.trim().is_empty() { "(kosong)".to_string() } else { v.to_string() };
                                ui.horizontal(|ui| {
                                    ui.label(semi(&c.nama, 13.0));
                                    ui.label(lembut(format!("·  {}", c.kolom)).size(12.5));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        match bisa(c) {
                                            Ok(_) => {
                                                if tautan(ui, "restart", "Kembalikan")
                                                    .on_hover_text(format!("Kembalikan ke: {}", kosong(&c.lama)))
                                                    .clicked()
                                                {
                                                    kembalikan = Some(vec![c.clone()]);
                                                }
                                            }
                                            Err(alasan) => {
                                                ui.label(teks(alasan, 11.0).color(TEKS_PUDAR));
                                            }
                                        }
                                    });
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(teks(kosong(&c.lama), 12.5).color(TEKS_LEMBUT).strikethrough());
                                    ui.label(teks("→", 12.5).color(TEKS_LEMBUT));
                                    ui.label(teks(kosong(&c.baru), 12.5).color(PRIMER));
                                });
                                ui.add_space(3.0);
                            }
                        });
                        ui.add_space(12.0);
                    }
                    ui.add_space(4.0);
                    ui.label(lembut("Riwayat hanya tersimpan di komputer ini dan ikut dalam Cadangan data.").size(12.0));
                });
            });
        });
        if ekspor {
            self.ekspor_riwayat(&cocok);
        }
        if let Some(k) = kembalikan {
            self.kembalikan_dari_riwayat(&k);
        }
        if ke_konfirmasi {
            self.konfirmasi_excel = Some(String::new());
        }
        if batal_semua {
            self.batalkan_ubahan_excel();
        }
        if let Some(f) = buka {
            let _ = open::that_detached(f.parent().unwrap_or(&f));
        }
    }

    fn ui_bantuan(&mut self, ui: &mut egui::Ui) {
        let aksi = Cell::new(None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::default().inner_margin(Margin::same(28)).show(ui, |ui| {
                tengah_maks(ui, 900.0, |ui| {
                    kartu(ui, |ui| {
                        kepala_kartu(ui, "Alur kerja", "Empat langkah dari Excel sampai lembar tercetak", |_| {});
                        ui.add_space(12.0);
                        for (i, (ik, judul, ket, a)) in [
                            ("upload-minimalistic", "Masukkan file Excel", "Unduh Daftar Peserta Didik dari Dapodik, lalu seret ke aplikasi atau klik Pilih File Excel di Beranda.", Halaman::Beranda),
                            ("users-group-two-rounded", "Pilih & lengkapi data anak", "Di Data Anak, centang anak yang akan dicetak. Klik nama anak untuk mengisi data yang tidak ada di Excel, misalnya golongan darah dan imunisasi.", Halaman::DataAnak),
                            ("eye", "Periksa pratinjau", "Lihat lembar setiap anak persis seperti akan dicetak. Gunakan panah ← → untuk berpindah anak.", Halaman::Pratinjau),
                            ("printer-minimalistic", "Buat dokumen Word", "Di Cetak, pilih cara menyimpan lalu klik Buat Dokumen Word. Buka filenya dan cetak dari Word.", Halaman::Cetak),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if i > 0 {
                                pemisah(ui);
                                ui.add_space(8.0);
                            }
                            ui.horizontal(|ui| {
                                ikon_kotak(ui, ik, PRIMER, PRIMER_MUDA, 40.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(semi(format!("{}. {judul}", i + 1), 14.0));
                                    ui.add(egui::Label::new(lembut(ket)).wrap());
                                });
                            });
                            let _ = a;
                            ui.add_space(8.0);
                        }
                    });
                    ui.add_space(12.0);
                    dua_kolom(
                        ui,
                        0.5,
                        |ui| {
                            kartu(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ikon_kotak(ui, "calendar-mark", SUKSES, SUKSES_MUDA, 36.0);
                                    ui.label(semi("Tahun ajaran & kelompok", 14.5));
                                });
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(teks(
                                    "Tahun ajaran dihitung dari tanggal unduh Excel. Kelompok A memakai tahun ajaran itu, \
                                     Kelompok B memakai tahun ajaran sebelumnya (karena masuk setahun lebih dulu). \
                                     Aturan ini bisa diubah di Pengaturan → Tahun ajaran.",
                                    13.0,
                                ))
                                .wrap());
                                ui.add_space(4.0);
                                if tautan(ui, "alt-arrow-right", "Buka pengaturan tahun ajaran").clicked() {
                                    aksi.set(Some(Aksi::Atur(TabPengaturan::TahunAjaran)));
                                }
                            });
                        },
                        |ui| {
                            kartu(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ikon_kotak(ui, "document-text", INFO, INFO_MUDA, 36.0);
                                    ui.label(semi("Bentuk lembar sendiri", 14.5));
                                });
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(teks(
                                    "Ingin logo sekolah atau tata letak lain? Simpan bentuk bawaan ke Word, ubah di Word \
                                     dengan tetap mempertahankan kode seperti {{nama}}, lalu pilih file itu di Pengaturan.",
                                    13.0,
                                ))
                                .wrap());
                                ui.add_space(4.0);
                                if tautan(ui, "alt-arrow-right", "Buka pengaturan bentuk lembar").clicked() {
                                    aksi.set(Some(Aksi::Atur(TabPengaturan::Lembar)));
                                }
                            });
                        },
                    );
                    ui.add_space(12.0);
                    kartu(ui, |ui| {
                        ui.horizontal(|ui| {
                            ikon_kotak(ui, "shield-check", SUKSES, SUKSES_MUDA, 36.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(semi("Privasi data anak", 14.5));
                                ui.add(egui::Label::new(lembut(
                                    "Aplikasi bekerja tanpa internet. NIK, nomor KK, dan alamat hanya dibaca dari file Excel di komputer ini. \
                                     Isian yang Anda ketik tersimpan otomatis di komputer ini saja.",
                                ))
                                .wrap());
                            });
                        });
                    });
                });
            });
        });
        self.jalankan(aksi.get());
    }

    // ------------------------------------------------------------ Lapisan
    /// Tampilan saat file sedang diseret ke jendela.
    fn ui_seret(&mut self, ctx: &egui::Context) {
        let melayang = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !melayang || (self.halaman == Halaman::Beranda && self.data.is_none()) {
            return;
        }
        let rect = ctx.content_rect();
        egui::Area::new(egui::Id::unique("seret")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(17, 24, 39, 150));
            let kotak = Rect::from_center_size(rect.center(), Vec2::new(420.0, 180.0));
            ui.painter().rect_filled(kotak, 16.0, KARTU);
            kotak_putus(ui.painter(), kotak.shrink(10.0), PRIMER);
            gambar_ikon("cloud-upload", PRIMER, 40.0).paint_at(ui, Rect::from_center_size(kotak.center() - Vec2::new(0.0, 30.0), Vec2::splat(40.0)));
            ui.painter().text(kotak.center() + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, "Lepaskan: file Excel, foto, atau folder foto", huruf(FONT_SEMI, 16.0), TEKS);
            ui.painter().text(kotak.center() + Vec2::new(0.0, 42.0), Align2::CENTER_CENTER, "Data anak akan diganti dengan isi file ini", egui::FontId::proportional(12.5), TEKS_LEMBUT);
        });
    }

    fn ui_dialog_kolom(&mut self, ctx: &egui::Context) {
        let (Some(peta), Some(data)) = (self.dialog_kolom.as_mut(), self.data.as_ref()) else { return };
        let mut aksi: Option<bool> = None; // true = simpan, false = batal
        let r = egui::Modal::new(egui::Id::unique("dialog_kolom"))
            .frame(egui::Frame::default().fill(KARTU).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.horizontal(|ui| {
                    ikon_kotak(ui, "tuning-2", PRIMER, PRIMER_MUDA, 42.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(tebal("Cocokkan kolom Excel", 18.0));
                        ui.label(lembut("Jika nama kolom di file berbeda, pilih kolom yang isinya sesuai."));
                    });
                });
                ui.add_space(12.0);
                egui::ScrollArea::vertical().max_height(430.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (kunci, label) in KOLOM_PENTING {
                        let otomatis = data.kolom.iter().find(|k| k.kunci == *kunci).filter(|_| !peta.contains_key(*kunci));
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(190.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_width(190.0);
                                ui.label(sedang(*label, 13.0));
                            });
                            if let Some(k) = otomatis {
                                ikon(ui, "check-circle", SUKSES, 15.0);
                                ui.label(teks(format!("Terbaca: {}", k.label), 12.5).color(TEKS_SEDANG));
                            } else {
                                let pilih = peta.get(*kunci).cloned().unwrap_or_default();
                                let teks_pilih = data.kolom.iter().find(|k| k.kunci == pilih).map(|k| k.label.clone()).unwrap_or_else(|| "— Tidak ada —".into());
                                egui::ComboBox::from_id_salt(("peta_kolom", *kunci))
                                    .selected_text(sedang(teks_pilih, 13.0))
                                    .width(300.0)
                                    .height(320.0)
                                    .show_ui(ui, |ui| {
                                        let mut nilai = pilih.clone();
                                        ui.selectable_value(&mut nilai, String::new(), "— Tidak ada —");
                                        for k in &data.kolom {
                                            ui.selectable_value(&mut nilai, k.kunci.clone(), k.label.as_str());
                                        }
                                        if nilai != pilih {
                                            if nilai.is_empty() {
                                                peta.remove(*kunci);
                                            } else {
                                                peta.insert(kunci.to_string(), nilai);
                                            }
                                        }
                                    });
                            }
                        });
                    }
                });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.label(lembut("Pilihan disimpan dan dipakai lagi saat membuka file Excel berikutnya.").size(12.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tombol(ui, JenisTombol::Utama, "check-circle", "Simpan").clicked() {
                            aksi = Some(true);
                        }
                        if tombol(ui, JenisTombol::Sekunder, "", "Batal").clicked() {
                            aksi = Some(false);
                        }
                    });
                });
            });
        if r.should_close() && aksi.is_none() {
            aksi = Some(false);
        }
        match aksi {
            Some(true) => {
                let peta = self.dialog_kolom.take().unwrap_or_default();
                self.simpan.pengaturan.peta_kolom = peta.into_iter().filter(|(_, v)| !v.is_empty()).collect();
                self.muat_ulang_excel();
            }
            Some(false) => self.dialog_kolom = None,
            None => {}
        }
    }

    fn ui_toast(&mut self, ctx: &egui::Context) {
        let t = ctx.input(|i| i.time);
        for x in &mut self.toast {
            if x.sampai == 0.0 {
                x.sampai = t + 3.5;
            }
        }
        self.toast.retain(|x| x.sampai > t);
        if self.toast.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, [-24.0, -24.0])
            .show(ctx, |ui| {
                for x in &self.toast {
                    let (warna, _, _, ik) = x.nada.warna();
                    egui::Frame::default()
                        .fill(KARTU)
                        .stroke(Stroke::new(1.0, GARIS))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 11))
                        .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(28) })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ikon(ui, ik, warna, 18.0);
                                ui.label(sedang(&x.teks, 13.5));
                            });
                        });
                    ui.add_space(6.0);
                }
            });
    }
}


#[cfg(test)]
mod uji {
    use super::*;
    use crate::excel::normalisasi_kunci;

    fn anak(nipd: &str, rombel: &str) -> Siswa {
        let mut s = Siswa::default();
        s.kolom.insert(normalisasi_kunci("NIPD"), nipd.into());
        s.kolom.insert(normalisasi_kunci("Rombel Saat Ini"), rombel.into());
        s
    }

    #[test]
    fn cakupan_rombel_dan_kelompok() {
        let data = DataExcel {
            siswa: vec![anak("1", "A1"), anak("2", "A2"), anak("3", "A2"), anak("4", "B1")],
            ..Default::default()
        };
        let terpilih: HashSet<String> = [data.siswa[3].id()].into();
        let jumlah = |c: Cakupan| data.siswa.iter().filter(|s| c.cocok(s, &terpilih)).count();
        assert_eq!(jumlah(Cakupan::Semua), 4);
        assert_eq!(jumlah(Cakupan::Kelompok("A".into())), 3);
        assert_eq!(jumlah(Cakupan::Rombel("A2".into())), 2);
        assert_eq!(jumlah(Cakupan::Rombel("B1".into())), 1);
        assert_eq!(jumlah(Cakupan::Dicentang), 1);
        let r = daftar_rombel(&data);
        assert_eq!(r[0].0, "A");
        assert_eq!(r[0].1, 3);
        assert_eq!(r[0].2, vec![("A1".to_string(), 1), ("A2".to_string(), 2)]);
    }
}
