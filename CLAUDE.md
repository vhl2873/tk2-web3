# CLAUDE.md

## Dự án: GửiVề Lite — Thanh toán kiều hối có ràng buộc mục đích

### Bối cảnh

Bài dự thi hackathon Stellar Cấp độ 3: "Advanced Smart Contracts +
Production-Ready dApp". Đây đồng thời là nguyên mẫu cho đề xuất Cấp độ 4
(GửiVề) đã nộp cho Stellar Builder Team.

Bài toán: người Việt lao động ở nước ngoài gửi tiền về nhưng không có cách
nào đảm bảo tiền được dùng đúng mục đích (học phí, thuốc men). Giải pháp:
chia khoản gửi thành các "phong bì" có ràng buộc, mỗi phong bì chỉ chi được
tại merchant đúng loại đã xác minh.

Người chấm đánh giá: giao tiếp giữa các hợp đồng, event realtime, CI/CD, độ
phủ test, kiến trúc production, tài liệu.

### Kiến trúc

Cargo workspace, 3 contract trong `contracts/`:

- `merchant_registry` — admin thêm/thu hồi merchant, phân loại theo
  `Category` (School, Pharmacy, Clinic). Có timelock khi thêm merchant mới.
- `factory` — deploy một contract `allocation` cho mỗi khoản gửi, đăng ký
  vào registry.
- `allocation` — giữ escrow, chia phong bì, xử lý chi tiêu và hết hạn.

Luồng cross-contract chính:

```
allocation.redeem() → merchant_registry.verify_merchant(addr, category)
                    → token::Client.transfer() tới merchant
```

Frontend: `web/` — Next.js App Router + TypeScript + Tailwind + Stellar
Wallets Kit. Ba vai trò, ba giao diện: người gửi / người nhận / merchant.

> Lưu ý: repo hiện tại (`contracts/campaign`, `contracts/registry`) vẫn là
> code crowdfunding cũ từ nền tảng gốc — chưa đổi tên/viết lại theo kiến
> trúc `merchant_registry`/`factory`/`allocation` ở trên. README.md cũng
> vẫn mô tả kiến trúc cũ kèm địa chỉ đã deploy trên testnet, không còn
> đúng. Cả hai cần cập nhật khi contract mới được viết và deploy lại.

### API hợp đồng allocation

```
fn fund(sender, receiver, envelopes: Vec<(Category, i128, u64)>, free_cash: i128)
fn redeem(receiver, merchant, envelope_id, amount) -> Result<i128, Error>
fn withdraw_free(receiver, amount) -> Result<i128, Error>
fn sweep_expired() -> Result<i128, Error>
fn get_envelopes(receiver) -> Vec<Envelope>
```

### Quy tắc nghiệp vụ BẤT BIẾN

Đây là các ràng buộc đạo đức của sản phẩm, không được thay đổi vì lý do kỹ
thuật:

1. Phong bì hết hạn chuyển thành TIỀN TỰ DO cho người nhận. TUYỆT ĐỐI không
   hoàn về người gửi. Sản phẩm không được trở thành công cụ giữ tiền làm
   con tin.
2. Người gửi chỉ được ràng buộc tối đa 70% khoản gửi. Phần còn lại luôn là
   tiền tự do người nhận toàn quyền sử dụng.
3. Người nhận luôn nhìn thấy rõ mình có quyền gì với từng phong bì.
4. Chỉ merchant đã xác minh và ĐÚNG LOẠI mới nhận được tiền từ phong bì.
5. Hoàn tiền chỉ trong vòng 24 giờ kể từ lúc chi.

Nếu một yêu cầu mâu thuẫn với các quy tắc trên, phải nói rõ thay vì âm thầm
làm theo.

### Quy tắc code contract

- KHÔNG dùng `panic!` hay `unwrap()` trong đường dẫn công khai. Luôn trả
  `Result<T, Error>` với `#[contracterror]`, mã lỗi đánh số rõ ràng.
- Mọi hàm đụng tới tiền hoặc quyền admin phải có `require_auth()`.
- Chọn đúng loại storage (instance / persistent / temporary) và luôn
  `extend_ttl`. Giải thích lựa chọn bằng comment.
- Mọi thay đổi trạng thái phải `env.events().publish()` với topic có cấu
  trúc: `(symbol_short!("redeem"), receiver, merchant) → (envelope_id,
  amount, remaining)`.
- Số tiền dùng `i128`, kiểm tra tràn số bằng `checked_add` / `checked_sub`.
- Viết test NGAY sau mỗi hàm, không để dồn cuối. Mỗi hàm cần cả case thành
  công lẫn case lỗi. Dùng `env.ledger().set_timestamp()` để test biên thời
  gian.

### Quy tắc frontend

- Mobile-first: thiết kế cho 390px TRƯỚC, rồi mới thêm `md:` `lg:`.
- Mọi component hiển thị dữ liệu phải có đủ 4 trạng thái: skeleton loading
  / rỗng / lỗi có nút thử lại / có dữ liệu.
- Trạng thái giao dịch 4 bước: đang chờ ký → đã gửi lên mạng → thành công →
  thất bại. Bước thành công phải có link Stellar Expert.
- Ánh xạ mã lỗi contract sang thông báo tiếng Việt trong `lib/errors.ts`.
  Bắt buộc xử lý: ví chưa cài, người dùng từ chối ký, số dư không đủ.
- Số tiền dùng `font-variant-numeric: tabular-nums`.
- Địa chỉ ví rút gọn dạng `GABC…4X7Q` kèm nút copy.
- Chỉ dùng icon `lucide-react`, không emoji.

Chi tiết mobile-first (áp dụng cùng với các quy tắc trên):

1. Class Tailwind KHÔNG tiền tố = style cho mobile; chỉ mở rộng dần bằng
   `sm:`/`md:`/`lg:` cho màn lớn hơn. Không dùng `max-*` breakpoint trừ khi
   thật sự cần "chỉ áp dụng dưới X".
2. Mọi phần tử bấm được (button, link, input chọn) phải có vùng chạm tối
   thiểu 44×44px.
3. Không bao giờ để trang cuộn ngang. Bảng/code block dài phải tự cuộn
   trong container riêng (`overflow-x-auto`), không kéo giãn `<body>`.
4. Input/form field dùng cỡ chữ tối thiểu 16px để tránh Safari iOS tự zoom
   khi focus.
5. Mặc định layout 1 cột trên mobile; nhiều cột chỉ bắt đầu từ `md:` trở
   lên.
6. Ảnh/media dùng `max-w-full h-auto`, không set width cứng theo px.
7. Trước khi coi một trang là xong, kiểm tra thủ công ở viewport 375px.

### Thứ tự ưu tiên khi thiết kế

1. Ràng buộc cứng ở mục "Quy tắc frontend" LUÔN thắng.
2. Trong phạm vi đó, skill frontend-design quyết định hướng thẩm mỹ.
3. web-design-guidelines dùng để audit sau khi code xong.
4. react-best-practices áp dụng khi refactor hoặc gặp vấn đề hiệu năng.

### Quy ước commit

Conventional Commits (`feat:`, `fix:`, `test:`, `ci:`, `docs:`, `refactor:`).
Mỗi commit là một đơn vị công việc hoàn chỉnh và build được. KHÔNG gộp
nhiều tính năng vào một commit — lịch sử git sẽ bị chấm điểm. Cần tối thiểu
10 commit có ý nghĩa.

### Cách làm việc

- Trước khi viết code cho một giai đoạn, trình bày kế hoạch ngắn gọn và
  đợi duyệt.
- Sau khi sửa contract, luôn chạy:
  `cargo fmt && cargo clippy -- -D warnings && cargo test`
- Nếu không chắc về API của soroban-sdk hoặc stellar-cli phiên bản hiện
  tại, phải nói rõ là không chắc thay vì đoán.
- Trả lời bằng tiếng Việt, comment trong code bằng tiếng Anh.
