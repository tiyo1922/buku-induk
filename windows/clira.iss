; Installer Windows untuk CLIRA (Inno Setup 6).
; Dibuat otomatis oleh .github/workflows/rilis.yml:
;   iscc /DVersi=0.2.0 windows\clira.iss
; Hasil: target\CLIRA-Setup-windows-x64.exe
;
; Dipasang per pengguna (tanpa izin admin) ke %LOCALAPPDATA%\Programs\CLIRA, supaya fitur
; "Pembaruan" di dalam aplikasi tetap bisa mengganti file programnya sendiri.
; Data aplikasi (pengaturan, isian, foto, riwayat) ada di %APPDATA%\Buku Induk Anak Didik dan
; TIDAK dihapus saat aplikasi di-uninstall atau dipasang ulang.

#ifndef Versi
  #define Versi "0.0.0"
#endif

[Setup]
; Jangan pernah mengganti AppId: dipakai Windows untuk mengenali instalasi lama saat memperbarui,
; dan dipakai aplikasi (src/pembaruan.rs) untuk memperbarui nomor versi di daftar aplikasi.
AppId={{8BCEB53A-64D8-437C-9601-2A245C276ADB}
AppName=CLIRA
AppVersion={#Versi}
AppVerName=CLIRA {#Versi}
AppPublisher=CLIRA
AppPublisherURL=https://github.com/tiyo1922/buku-induk
AppSupportURL=https://github.com/tiyo1922/buku-induk/issues
AppUpdatesURL=https://github.com/tiyo1922/buku-induk/releases
AppComments=Buku Induk Anak Didik TK
VersionInfoVersion={#Versi}
VersionInfoDescription=Pemasang CLIRA — Buku Induk Anak Didik
DefaultDirName={autopf}\CLIRA
DefaultGroupName=CLIRA
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target
OutputBaseFilename=CLIRA-Setup-windows-x64
SetupIconFile=..\assets\logo\clira.ico
UninstallDisplayIcon={app}\CLIRA.exe
UninstallDisplayName=CLIRA — Buku Induk Anak Didik
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; Tutup CLIRA yang sedang terbuka sebelum menimpa filenya, lalu buka lagi sesudahnya.
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "id"; MessagesFile: "compiler:Default.isl"

[Messages]
; Inno Setup tidak menyertakan bahasa Indonesia resmi; teks utama diterjemahkan di sini.
SetupAppTitle=Pemasangan
SetupWindowTitle=Pemasangan %1
WelcomeLabel1=Selamat datang di pemasangan [name]
WelcomeLabel2=[name/ver] akan dipasang di komputer ini.%n%nSebaiknya tutup aplikasi lain sebelum melanjutkan.
ButtonBack=< &Kembali
ButtonNext=&Lanjut >
ButtonInstall=&Pasang
ButtonCancel=Batal
ButtonFinish=&Selesai
ButtonBrowse=&Pilih...
SelectDirLabel3=CLIRA akan dipasang di folder berikut.
SelectDirBrowseLabel=Klik Lanjut untuk meneruskan, atau Pilih untuk memilih folder lain.
WizardSelectDir=Pilih Lokasi Pemasangan
SelectDirDesc=Di mana CLIRA akan dipasang?
WizardSelectTasks=Pilihan Tambahan
SelectTasksDesc=Pilihan tambahan apa yang ingin dijalankan?
SelectTasksLabel2=Pilih tugas tambahan saat memasang [name], lalu klik Lanjut.
WizardReady=Siap Dipasang
ReadyLabel1=CLIRA siap dipasang di komputer ini.
ReadyLabel2a=Klik Pasang untuk mulai memasang.
WizardInstalling=Sedang Memasang
InstallingLabel=Tunggu sebentar, [name] sedang dipasang di komputer ini.
FinishedHeadingLabel=Pemasangan [name] selesai
FinishedLabelNoIcons=[name] sudah terpasang di komputer ini.
FinishedLabel=[name] sudah terpasang. Aplikasi dapat dibuka dari ikon yang dibuat.
ClickFinish=Klik Selesai untuk menutup pemasangan.
ExitSetupTitle=Batalkan Pemasangan
ExitSetupMessage=Pemasangan belum selesai. Jika dibatalkan sekarang, aplikasi tidak akan terpasang.%n%nBatalkan pemasangan?
ConfirmUninstall=Hapus %1 dari komputer ini?%n%nData buku induk (isian, foto, riwayat) tidak ikut terhapus.
UninstalledAll=%1 sudah dihapus dari komputer ini.

[CustomMessages]
id.IkonDesktop=Buat ikon di &Desktop
id.Tambahan=Ikon tambahan:
id.Buka=Buka CLIRA sekarang

[Tasks]
Name: "desktopicon"; Description: "{cm:IkonDesktop}"; GroupDescription: "{cm:Tambahan}"

[Files]
Source: "..\target\release\buku_induk.exe"; DestDir: "{app}"; DestName: "CLIRA.exe"; Flags: ignoreversion
; SumatraPDF (GPLv3) untuk cetak langsung ke printer; diunduh saat build, lihat rilis.yml.
Source: "sumatra\SumatraPDF.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "sumatra\COPYING.txt"; DestDir: "{app}\SumatraPDF-lisensi"; Flags: ignoreversion
Source: "sumatra\BACA-SAYA.txt"; DestDir: "{app}\SumatraPDF-lisensi"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\CLIRA"; Filename: "{app}\CLIRA.exe"; Comment: "Buku Induk Anak Didik TK"
Name: "{autodesktop}\CLIRA"; Filename: "{app}\CLIRA.exe"; Comment: "Buku Induk Anak Didik TK"; Tasks: desktopicon

[Run]
Filename: "{app}\CLIRA.exe"; Description: "{cm:Buka}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Sisa dari fitur Pembaruan di dalam aplikasi.
Type: files; Name: "{app}\.CLIRA.exe.lama"
Type: filesandordirs; Name: "{app}\pembaruan-baru"
; Pengaturan & cache yang dibuat SumatraPDF versi portabel di sampingnya.
Type: files; Name: "{app}\SumatraPDF-settings.txt"
Type: filesandordirs; Name: "{app}\sumatrapdfcache"
