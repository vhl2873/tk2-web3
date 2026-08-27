# CLAUDE.md

## Kiến trúc dự án

**GửiVề Lite — Purpose-Bound Envelope Payments.** Đây là bước đầu của một lộ
trình dài hạn: kiều hối có ràng buộc mục đích trên Soroban (Stellar). Bản
Lite này là nguyên mẫu on-chain của ý tưởng, không phải bài tập độc lập.

Ba contract, giao tiếp qua cross-contract call:

- `merchant_registry` — admin thêm/thu hồi merchant, phân loại theo
  `Category` (vd. `SCHOOL`, `PHARMACY`). Expose `verify_merchant(addr,
  category)` cho contract khác gọi vào.
- `factory` — deploy một `allocation` contract mới cho mỗi lần gửi tiền
  (mỗi khoản gửi = một contract instance riêng, deploy xác định qua salt).
  Giữ danh sách allocation đã deploy để phục vụ lịch sử.
- `allocation` — logic chính của một khoản gửi: `fund()` nhận tiền và chia
  thành các phong bì (`Envelope`, mỗi phong bì có category/số dư/hạn dùng)
  cộng một phần tiền tự do; `redeem()` gọi cross-contract sang
  `merchant_registry.verify_merchant()` để xác nhận merchant đúng loại với
  phong bì trước khi chuyển token; `withdraw_free()` rút tiền tự do;
  `sweep_expired()` chuyển số dư phong bì hết hạn thành tiền tự do **cho
  người nhận** (không trả lại người gửi — đây là ràng buộc đạo đức cốt lõi
  của sản phẩm, không phải chi tiết kỹ thuật ngẫu nhiên).

Luồng cross-contract quan trọng nhất: `allocation.redeem()` →
`merchant_registry.verify_merchant()` → `token::Client.transfer()`. Chuỗi
ba tầng này có lý do nghiệp vụ rõ ràng (đúng merchant mới được giải ngân),
khác với gọi chéo chỉ để có mặt cho đủ.

README.md hiện vẫn mô tả kiến trúc crowdfunding cũ (`registry`/`factory`/
`campaign`) kèm địa chỉ đã deploy trên testnet — những địa chỉ đó **không
còn đúng** với kiến trúc mới và cần cập nhật khi contract mới được viết và
deploy lại.

## Quy tắc bắt buộc

### Mobile-first (frontend)

1. Thiết kế từ breakpoint nhỏ nhất trước (viewport ~360-390px). Class
   Tailwind KHÔNG tiền tố = style cho mobile; chỉ mở rộng dần bằng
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
