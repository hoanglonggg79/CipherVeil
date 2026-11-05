# YÊU CẦU KỸ THUẬT VÀ KIẾN TRÚC PHẦN MỀM
## ỨNG DỤNG BẢO MẬT CHAT ẨN DANH TRÊN WINDOWS (P2P + TOR / ARTI)

---

### 1. TỔNG QUAN DỰ ÁN (PROJECT OVERVIEW)

* **Mục tiêu:** Phát triển ứng dụng trò chuyện Windows (Desktop App) có tính bảo mật tuyệt đối, ẩn danh hóa hoàn toàn lưu lượng mạng, mã hóa dữ liệu đầu cuối (E2EE) và bảo vệ dữ liệu cục bộ chống lại các kỹ thuật điều tra số (Anti-Forensics / Reverse Engineering).
* **Đối tượng sử dụng:** Người dùng có yêu cầu bảo mật cao, không chấp nhận việc lưu trữ dữ liệu trung tâm hay quản lý định danh qua Email/Số điện thoại.
* **Mô hình hệ thống:** Phi tập trung (Peer-to-Peer / Onion-routed), không server trung tâm (Serverless Architecture).
* Thoái mái chia nhiều module nhỏ để dễ quản lý, không nhất thiết phải gom một cục vừa nặng vừa khó bảo trì sau này!

---

### 2. CÔNG NGHỆ ĐỀ XUẤT (TECH STACK RECOMMENDED)

| Thành phần | Công nghệ đề xuất | Lý do lựa chọn |
| :--- | :--- | :--- |
| **Language** | **Rust** | Quản lý bộ nhớ an toàn (Memory Safety), hiệu năng cao, tối ưu chống dịch ngược, hỗ trợ tốt nhất cho thư viện Tor/Arti. |
| **GUI Framework** | **Tauri (Rust + HTML/TS)** hoặc **Iced / Slint (Pure Rust)** | Tauri nhẹ, ít tiêu tốn tài nguyên hơn Electron; bảo mật hơn nhờ việc quản lý backend hoàn toàn bằng Rust. |
| **Network & Privacy** | **Arti (`arti-client`)** | Implementation chính thức của Tor bằng Rust. Cho phép nhúng trực tiếp Tor Client vào ứng dụng mà không cần cài file ngoài. |
| **Crypto Primitive** | **`ed25519-dalek`**, **`x25519-dalek`**, **`ring`**, **`chacha20poly1305`** | Thư viện mật mã mã nguồn mở uy tín, đạt tiêu chuẩn công nghiệp. |
| **Local Database** | **SQLite + SQLCipher** (hoặc **sled** mã hóa) | Cơ sở dữ liệu cục bộ mã hóa bằng AES-256 (Mật khẩu cấp từ Argon2id). |

---

### 3. QUY TRÌNH ĐỊNH DANH VÀ KHỞI TẠO PHIÊN (IDENTITY & SESSION MANAGEMENT)

```
[Khởi động ứng dụng lần đầu]
       │
       ├──► Sinh Cặp Khóa Cục Bộ (Ed25519 / X25519)
       ├──► Hiển thị Mnemonic Seed Phrase (12/24 từ khôi phục)
       └──► Yêu cầu Thiết lập Master Password / PIN
       │
       ▼
[Tạo DB Cục Bộ Đã Mã Hóa (SQLCipher)]
  - Master Key (từ Password qua Argon2id) mã hóa Private Key
       │
       ▼
[Khởi động các lần tiếp theo]
       │
       ├──► Nhập Master Password ──(Giải mã)──► Đọc Private Key vào RAM
       ├──► Khởi chạy Arti Engine (Nhúng ngầm)
       └──► Đăng ký/Lắng nghe Onion Service (P2P Listener)
```

#### 3.1. Quản lý định danh (Identity Generation)
1. **Không Server Đăng Ký:** Không dùng Email, SĐT, Username trung tâm.
2. **Identity Key:** Mỗi client tự sinh một cặp khóa Ed25519 (Master Identity). Public Key của cặp khóa này chính là "ID người dùng" (Address) dùng để kết nối.
3. **Mnemonic Phrase:** Hỗ trợ chuẩn BIP-39 để sinh ra Seed Phrase giúp người dùng sao lưu và khôi phục định danh khi chuyển máy.

#### 3.2. Mã hóa dữ liệu lưu trữ (At-Rest Encryption)
1. Yêu cầu nhập **Master Password** khi ứng dụng mở.
2. Sử dụng thuật toán **Argon2id** để băm Master Password thành **Storage Encryption Key**.
3. Mọi file cấu hình, tin nhắn, danh bạ phải được lưu trữ trong Database mã hóa hoàn toàn (SQLCipher / AES-256-GCM).

---

### 4. GIAO THỨC CHAT & MÃ HÓA MẠNG (NETWORKING & CRPTOGRAPHY)

#### 4.1. Định tuyến ẩn danh (Network Anonymity via Arti)
* Ứng dụng phải nhúng `arti-client` trực tiếp trong mã nguồn.
* Tất cả kết nối mạng giữa các node chat phải chạy thông qua Tor Onion Services.
* **Địa chỉ nhận tin:** Mỗi client chạy một Onion Service ngầm. Kết nối giữa 2 người dùng là kết nối trực tiếp qua mạng Tor (End-to-End Tor Circuit).
* Chi tiết kết nối: `Client A` -> `Tor Circuit` -> `Client B Onion Address`.

#### 4.2. Mã hóa tin nhắn đầu cuối (E2EE)
* **Giao thức mã hóa:** Triển khai **Signal Protocol** (hoặc biến thể dựa trên **Double Ratchet Algorithm** + **X3DH**).
* **Perfect Forward Secrecy (PFS):** Mỗi tin nhắn được mã hóa bằng một khóa phiên (Session Key) thay đổi liên tục. Nếu một khóa bị lộ, toàn bộ các tin nhắn quá khứ và tương lai không bị ảnh hưởng.
* **Xác thực chống Man-in-the-Middle (MitM):** Cung cấp tính năng so sánh Safety Numbers (Fingerprint băm từ Public Keys của 2 bên).

#### 4.3. Tin nhắn tự hủy (Ephemeral Messaging)
* Cho phép thiết lập khoảng thời gian tự hủy cho từng hội thoại (ví dụ: 5 phút, 1 giờ, 24 giờ).
* Khi hết thời gian, ứng dụng phải thực hiện **Zeroize/Overwriting** dữ liệu trong database và bộ nhớ RAM, không đơn thuần chỉ là câu lệnh `DELETE`.

---

### 5. YÊU CẦU BẢO MẬT PHÍA CLIENT (WINDOWS SPECIFIC SECURITY)

Lập trình viên cần đảm bảo triển khai đầy đủ các biện pháp phòng vệ nâng cao cho môi trường Windows:

#### 5.1. Quản lý Bộ nhớ (RAM Security)
* Sử dụng thư viện như `zeroize` trong Rust để xóa triệt để các biến chứa Key/Mật khẩu khỏi bộ nhớ ngay sau khi sử dụng xong.
* **Cấm Dump Memory:** Bật flag OS chống tạo Dump File khi app bị crash. Sử dụng API Windows `VirtualLock` để ngăn RAM chứa key bị ghi xuống file hoán đổi (`pagefile.sys` / `hiberfil.sys`).

#### 5.2. Chống phân tích tĩnh & động (Anti-Debugging / Anti-Analysis)
* **Anti-Debugging:** Tích hợp kiểm tra các API Windows (`IsDebuggerPresent`, `CheckRemoteDebuggerPresent`) để thoát ứng dụng ngay lập tức nếu phát hiện debugger (x64dbg, Cheat Engine, v.v.).
* **Anti-VM / Sandbox:** (Tùy chọn) Kiểm tra môi trường phân tích mã độc trước khi giải mã Key.
* **Obfuscation:** Cấu hình build sản phẩm với `strip = true` (xóa toàn bộ symbol debug). Sử dụng các công cụ làm rối binary nếu cần.

#### 5.3. Chống rò rỉ dữ liệu (Data Leak Prevention)
* **Disable Clipboard History:** Cấm hoặc cảnh báo khi lưu thông tin sensitive vào Clipboard. Tự động xóa Clipboard sau 30 giây nếu người dùng copy khóa/tin nhắn.
* **Prevent Screenshot (Tùy chọn):** Sử dụng Windows API `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` để ngăn các phần mềm quay màn hình / chụp ảnh màn hình lấy được nội dung chat.

---

### 6. CHECKLIST YÊU CẦU CẦN NGHIỆM THU (ACCEPTANCE CRITERIA FOR CODER)

- [ ] **Mạng & Định tuyến:**
  - [ ] App hoạt động thành công qua `arti-client` mà không cần cài ứng dụng Tor bên ngoài.
  - [ ] Không có bất kỳ gói tin unencrypted / direct IP nào bị rò rỉ ra ngoài mạng internet (Leak Test qua Wireshark).
- [ ] **Mật mã học:**
  - [ ] Đã triển khai thành công Double Ratchet Algorithm hoặc Signal Protocol.
  - [ ] Mỗi tin nhắn có ephemeral key riêng biệt (PFS).
- [ ] **Dữ liệu Cục bộ:**
  - [ ] Mở file database bằng công cụ đọc SQLite thông thường sẽ báo lỗi do dữ liệu bị mã hóa.
  - [ ] Khi nhập sai Master Password, ứng dụng từ chối mở và không để lộ Key trong RAM.
- [ ] **Bảo mật ứng dụng:**
  - [ ] Dữ liệu nhạy cảm trên RAM tự động xóa sạch khi ứng dụng đóng.
  - [ ] Đã tắt tính năng sinh symbol debug khi biên dịch bản Release (`cargo build --release`).

---

### 7. HƯỚNG DẪN BẮT ĐẦU CHO CODER (GETTING STARTED FOR DEVELOPERS)

1. **Khởi tạo project Tauri + Rust:**
   ```bash
   cargo install tauri-cli
   cargo tauri init
   ```
2. **Khai báo các Crate cần thiết trong `Cargo.toml`:**
   ```toml
   [dependencies]
   arti-client = { version = "*", features = ["tokio", "native-tls"] }
   tokio = { version = "1", features = ["full"] }
   ed25519-dalek = "2"
   x25519-dalek = "2"
   chacha20poly1305 = "0.10"
   zeroize = { version = "1.7", features = ["zeroize_derive"] }
   argon2 = "0.5"
   sqlx = { version = "*", features = ["sqlite", "tls-native-tls"] }
   ```
3. **Luồng phát triển ưu tiên:** 
   * `Giai đoạn 1`: Dựng Module Mật Mã (Keypair, Encrypt/Decrypt local DB).
   * `Giai đoạn 2`: Tích hợp `arti-client` và thiết lập kết nối Onion Service giữa 2 peer.
   * `Giai đoạn 3`: Triển khai giao thức Double Ratchet cho tin nhắn.
   * `Giai đoạn 4`: Làm UI (Tauri) & Áp dụng các kỹ thuật Hardening (Anti-debug, Memory zeroize).