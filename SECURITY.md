# Kebijakan Keamanan

## Versi yang didukung

Hanya rilis terbaru di cabang `master` yang menerima perbaikan keamanan.

## Melaporkan celah

**Jangan membuka issue publik** untuk celah keamanan.

Gunakan **GitHub → tab Security → "Report a vulnerability"** (private advisory) pada repositori ini:
<https://github.com/rhmt25/Unclone/security/advisories/new>

Sertakan deskripsi, langkah mereproduksi, dampak, versi Unclone, sistem operasi, dan (bila ada) usulan perbaikan.
Kami berusaha menanggapi dalam beberapa hari dan mengumumkan perbaikan setelah tersedia.

## Cakupan

Menarik: kehilangan atau kerusakan data (file hilang tanpa jejak di manifest, pemulihan ke path yang salah, file tertimpa),
penghapusan permanen yang tidak disengaja, keluar dari folder yang dipilih (path traversal lewat symlink/junction atau
manifest yang dimanipulasi), dan eksekusi kode lewat berkas yang dipindai atau laporan.

Di luar cakupan: serangan yang memerlukan akses administrator ke komputer pengguna, dan kelemahan pada pustaka pihak
ketiga yang sudah dilaporkan ke pengelolanya.
