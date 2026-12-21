# Aplikasi Buku Induk Anak Didik

Mengisi Lembar Buku Induk (Word) secara otomatis dari Excel "Daftar Peserta Didik" Dapodik.

## Cara pakai
Menu ada di sidebar kiri:

- **Beranda**: seret file Excel ke jendela atau klik *Pilih File Excel*. Setelah terbaca, tampil ringkasan (jumlah anak, kelompok, tahun ajaran, yang perlu dilengkapi), sumber data, dan langkah kerja.
- **Data Anak**: tabel semua anak dengan rombel apa adanya dari Excel (A1, A2, B1, …), pencarian, dan filter (semua anak, satu kelompok, satu rombel, kelengkapan). Centang anak yang akan dicetak. Klik satu baris untuk membuka panel kanan:
  - *Lengkapi data*: nama panggilan, golongan darah, imunisasi, dll. *Terapkan ke anak lain yang masih kosong* mengisi anak lain sekaligus.
  - *Semua data*: memperbaiki isian apa pun.
  - Semua ketikan tersimpan otomatis. Klik dua kali sebuah baris untuk langsung ke pratinjau.
- **Pratinjau**: lembar setiap anak persis seperti akan dicetak. Pilihan *Tampilkan* menyaring semua anak, satu kelompok (misalnya A), satu rombel (misalnya A1), atau anak yang dicentang. Pilih anak dari daftar kiri, atau tekan tombol/panah ← → di keyboard. Ukuran tampilan: Pas layar, 75%, 100%, atau 150%.
- **Cetak**: pilih *Yang dicetak* (sama dengan pilihan di Pratinjau) dan ukuran kertas, lalu:
  - **Cetak Sekarang**: pilih printer, jumlah salinan, dan bolak-balik, lalu tekan *Cetak*. Lembar langsung dikirim ke printer, sama persis dengan pratinjau. *Simpan PDF* di jendela yang sama menyimpan hasilnya sebagai PDF.
  - **Simpan sebagai File Word**: dibuat per kelompok, per rombel, satu file, atau per anak di folder yang dipilih.
- **Pengaturan**: tahun ajaran, data sekolah, isian otomatis, dan bentuk lembar.
- **Bantuan**: panduan singkat.

## Tahun ajaran & kelompok
- Tahun ajaran dasar ditentukan dari tanggal unduh Excel (Juli–Desember → tahun itu/tahun berikutnya). Bisa diatur manual di **Pengaturan**.
- Kelompok diambil dari huruf pertama Rombel (`A1` → A) dan hanya dipakai untuk menentukan tahun ajaran. Rombel sendiri ditampilkan dan dicetak apa adanya seperti di Excel (kotak Kelompok di lembar berisi `{{rombel}}`, misalnya A1).
- Aturan bawaan: **A = tahun ajaran dasar**, **B = satu tahun sebelumnya**. Untuk TA 2025/2026 cukup pakai Excel terbaru atau ubah tahun dasarnya.

## Template sendiri
Pengaturan → Template Word → *Simpan template bawaan*, ubah di Word, lalu pilih sebagai *Template sendiri*.
Tulis kode seperti `{{nama}}`, `{{ttl}}`, `{{ayah_nama}}` di tempat isian. Daftar lengkap kode ada di jendela Pengaturan.

## Membangun aplikasi
```bash
cargo build --release          # Windows: target/release/buku_induk.exe
sh mac/buat-app.sh             # Mac: target/Buku Induk.app
```
Mode tanpa tampilan (untuk uji cepat):
```bash
buku_induk cetak <file.xlsx> <folder-hasil> [satu|kelompok|rombel|siswa]
buku_induk pdf <file.xlsx> <file.pdf>
```

## Struktur kode
| File | Isi |
|---|---|
| `src/excel.rs` | Membaca Excel Dapodik (header 2 baris) |
| `src/isian.rs` | Pengaturan, aturan kelompok/tahun ajaran, daftar kode isian |
| `src/template.rs` | Template bawaan (A4/F4, 2 halaman per anak) |
| `src/docx.rs` | Mengganti `{{kode}}` di .docx dan menggabungkan banyak siswa |
| `src/cetak.rs` | Membuat file hasil |
| `src/app.rs` | Tampilan (egui): sidebar dan halaman Beranda, Data Anak, Pratinjau, Cetak, Pengaturan, Bantuan |
| `src/pratinjau.rs` | Pratinjau cetak: membaca isi Word yang sudah terisi lalu menggambarnya sebagai halaman; juga membuat PDF siap cetak dari tata letak yang sama |
| `src/pembaruan.rs` | Pembaruan dari GitHub Releases: cek versi, unduh, cocokkan SHA-256, tukar aplikasi, buka ulang |
| `src/printer.rs` | Cetak langsung: daftar printer & kirim PDF (CUPS `lpstat`/`lp` di macOS/Linux; di Windows PDF dibuka untuk dicetak) |
| `src/tema.rs` | Sistem tampilan: warna, huruf, ikon, dan komponen (tombol, kartu, tab, lencana) |

## Aset & lisensi
Semua aset gratis dan ikut tertanam di dalam aplikasi (tidak perlu internet).

| Aset | Folder | Lisensi |
|---|---|---|
| Ikon Solar (Outline 57 ikon, Bold 8 ikon menu aktif) | `assets/ikon/`, `assets/ikon/aktif/` | MIT — `assets/ikon/LICENSE-Solar.txt` |
| Font Plus Jakarta Sans (tampilan) | `assets/font/` | SIL Open Font License — `OFL-PlusJakartaSans.txt` |
| Font Tinos (kertas pratinjau, ukuran huruf sama dengan Times New Roman) | `assets/font/` | SIL Open Font License — `OFL-Tinos.txt` |


## Pembaruan aplikasi (GitHub)

Pengguna memperbarui dari **Pengaturan → Pembaruan**, tanpa membuka situs unduhan. Kalau ada versi baru, muncul juga kartu "Versi … tersedia" di bilah samping. Aplikasi hanya bertanya ke GitHub "versi terbaru apa". Tidak ada data anak atau sekolah yang dikirim. File yang diunduh dicocokkan dengan sidik jari SHA-256 sebelum dipasang.

Syarat: repositori GitHub harus **publik** (atau minimal rilisnya publik).

Cara menerbitkan versi baru:
1. Naikkan `version` di `Cargo.toml` (mis. `0.2.0`).
2. Tulis catatan untuk pengguna di `catatan-rilis/v0.2.0.md` (boleh dilewati).
3. Kirim ke GitHub dengan tag versi yang sama:
   ```bash
   git commit -am "Versi 0.2.0" && git tag v0.2.0 && git push && git push origin v0.2.0
   ```
4. GitHub Actions (`.github/workflows/rilis.yml`) membuat aplikasi Mac (Intel + Apple Silicon) dan Windows, lalu menerbitkan rilis berisi `BukuInduk-macos.zip`, `BukuInduk-windows-x64.zip`, installer `CLIRA-macos.dmg` dan `CLIRA-Setup-windows-x64.exe`, dan file `.sha256`-nya. Alamat repositori otomatis tertanam di aplikasi. Workflow ini juga bisa dijalankan manual dari tab **Actions** (Run workflow) untuk menguji build tanpa membuat rilis; hasilnya ada di bagian *Artifacts*.

Untuk build lokal, alamat repositori diatur lewat `BUKU_INDUK_REPO=pemilik/nama`. Tanpa itu, menu Pembaruan menampilkan "belum diatur".

Catatan macOS: aplikasi harus ada di folder yang bisa ditulisi (mis. Applications), bukan dijalankan langsung dari Downloads. Pertama kali dibuka dari hasil unduhan browser, klik kanan → Buka karena aplikasi belum ditandatangani Apple.

## Foto anak

- **Satu per satu**: Data Anak → pilih anak → *Tambah foto* (atau seret file foto ke jendela).
- **Sekaligus**: Data Anak → *Impor Foto* → pilih folder (atau seret foldernya). Nama file dicocokkan dengan NISN, No. induk (NIPD), NIK, atau nama anak, mis. `962.jpg`, `3195869300.jpg`, `Abdul Karim.jpg`. Sub-folder (mis. per rombel) ikut dibaca.
- Foto diputar sesuai info kamera, dipotong 3:4, lalu disimpan sebagai JPEG 450x600 hanya di komputer ini (macOS: `~/Library/Application Support/Buku-Induk-Anak-Didik/foto`).
- Foto otomatis masuk ke kotak "Photo 3 x 4" di lembar Word, pratinjau, PDF, dan cetak langsung. Di bentuk lembar sendiri, pakai kode `{{foto}}` di paragraf tersendiri.
- Format: JPG, PNG, WEBP, BMP (foto HEIC dari iPhone perlu diubah ke JPG dulu).

## Kolom Excel

- Semua kolom Excel bisa dilihat di Data Anak → tab *Data Excel*, dengan label **Dicetak** / **Tidak dicetak**.
- Nama kolom yang umum (mis. "Nama Lengkap", "Tgl Lahir", "L/P", "Kelas", "Nama Ayah") dikenali otomatis. Yang belum dikenali bisa dicocokkan di Beranda → *Cocokkan kolom*.
- Cek dari Terminal: `buku_induk kolom <file.xlsx>`.

## Cadangkan & pulihkan data

Pengaturan → *Cadangan data*:
- **Simpan Cadangan**: semua foto, isian manual, pengaturan (dan bentuk lembar sendiri) disimpan ke satu file `.zip`, misalnya di flashdisk.
- **Pilih File Cadangan**: membuka cadangan di komputer lain (Mac atau Windows). Isinya ditampilkan dulu sebelum dipulihkan. Pengaturan dan isian manual di komputer itu akan diganti, sedangkan foto ditambahkan.
- File Excel Dapodik tidak ikut dicadangkan. File cadangan berisi data pribadi anak, jadi simpan di tempat aman.

## Ubah data & riwayat perubahan

- Data Anak → tab *Data Excel*: isi kolom bisa diubah. Perubahan langsung dipakai di pratinjau/cetak, lalu ditulis ke file Excel lewat **Simpan ke Excel** (wajib mengetik `KONFIRMASI`). File yang sama ditimpa (Save), dan salinan file sebelum diubah disimpan di folder data aplikasi (`salinan-excel`). NIPD tidak bisa diubah. Belum bisa menambah kolom baru.
- Menu **Riwayat Perubahan**: semua perubahan yang sudah disimpan (waktu, file, anak, kolom, sebelum → sesudah), bisa dicari, diekspor ke CSV, dan dikembalikan (*Kembalikan* per isian atau *Kembalikan semua* per simpanan; tetap lewat Simpan ke Excel + KONFIRMASI). Riwayat per anak ada di bawah tab *Data Excel*. Riwayat ikut dalam Cadangan data.

## Logo & animasi pembuka

Nama aplikasi: **CLIRA**. Logo ada di `assets/logo/`:
`clira-ikon.svg` (ikon aplikasi), `clira-logo.svg` (tanda teal untuk dokumen),
`clira-tanda-putih.svg` (dipakai di dalam aplikasi), dan pilihan warna lain di `assets/logo/pilihan/`.
Ikon `.icns` untuk Mac dibuat otomatis oleh `mac/buat-app.sh`. Ikon `.exe` Windows (`assets/logo/clira.ico`) ditanam oleh `build.rs`
saat build di Windows; buat ulang file .ico setelah logo diubah dengan `buku_induk ikon-ico assets/logo/clira.ico`.

Saat aplikasi dibuka, logo dan nama CLIRA muncul di tengah layar; namanya memudar dan logonya meluncur ke sidebar (± 3 detik).
Klik atau tekan tombol apa saja untuk melewatinya. `BUKU_INDUK_PEMBUKA_LAMBAT=5` memperlambat animasi
5× untuk diperiksa; `BUKU_INDUK_PEMBUKA_LOG=1` mencetak frame rate animasi ke terminal.

## Installer Windows

`CLIRA-Setup-windows-x64.exe` dibuat dengan Inno Setup dari `windows/clira.iss`:

- dipasang per pengguna ke `%LOCALAPPDATA%\Programs\CLIRA` (tidak perlu admin), dengan pintasan di Start Menu
  dan pilihan ikon di Desktop; bisa di-uninstall dari **Settings → Apps**;
- fitur Pembaruan di dalam aplikasi tetap bekerja (mengganti `CLIRA.exe` di folder itu) dan ikut memperbarui
  nomor versi di daftar aplikasi Windows;
- data (pengaturan, isian, foto, riwayat) disimpan terpisah di `%APPDATA%\Buku Induk Anak Didik`, sehingga tidak
  ikut terhapus saat aplikasi di-uninstall atau dipasang ulang;
- `AppId` di `clira.iss` tidak boleh diganti (dipakai untuk mengenali instalasi lama).

- cetak langsung ke printer memakai **SumatraPDF** (GPLv3, disertakan apa adanya beserta lisensinya di
  `SumatraPDF-lisensi\`). Versi dan sidik jari SHA-256-nya dikunci di `rilis.yml`; untuk mengganti versi, ubah
  `SUMATRA_VERSI` dan `SUMATRA_SHA256` sekaligus. Pilihan dialog Cetak diteruskan: printer, salinan,
  susun per salinan (satu pekerjaan per salinan), bolak-balik, dan kertas A4 / F4 (Folio).

`BukuInduk-windows-x64.zip` tetap diterbitkan sebagai versi portabel dan sebagai file yang diunduh fitur Pembaruan.
Versi portabel tidak berisi SumatraPDF: di sana PDF dibuka untuk dicetak dari aplikasi PDF (kecuali SumatraPDF
sudah terpasang sendiri di komputer itu).

## Installer Mac (DMG)

`CLIRA-macos.dmg` dibuat oleh `mac/buat-dmg.sh` (setelah `mac/buat-app.sh`) memakai alat bawaan macOS.
Saat dibuka, jendelanya menampilkan ikon CLIRA, panah, dan folder Applications (latar dari `mac/dmg/latar.svg`,
digambar dengan `buku_induk svg-png`); pengguna tinggal menyeret CLIRA ke Applications.
Di dalam DMG aplikasinya bernama `CLIRA.app`; zip untuk fitur Pembaruan tetap berisi `Buku Induk.app`
(pembaruan mengganti aplikasi di tempatnya, apa pun namanya).

## Halaman unduhan & link pendek

Folder `docs/` diterbitkan lewat GitHub Pages (cabang `main`, folder `/docs`):

- https://tiyo1922.github.io/buku-induk/ — halaman unduhan CLIRA
- https://tiyo1922.github.io/buku-induk/windows — langsung mengunduh installer Windows versi terbaru
- https://tiyo1922.github.io/buku-induk/mac — langsung mengunduh DMG Mac versi terbaru

Link ini mengarah ke `releases/latest/download/…`, jadi tidak perlu diubah setiap ada rilis baru.
