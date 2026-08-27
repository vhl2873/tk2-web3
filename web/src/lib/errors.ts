// Ánh xạ lỗi contract (merchant_registry/factory/allocation) và lỗi ví sang
// thông báo tiếng Việt cho người dùng cuối.

export type ContractName = "merchant_registry" | "factory" | "allocation";

// Mã lỗi khớp đúng enum Error đã định nghĩa ở
// contracts/{merchant_registry,factory,allocation}/src/error.rs
const MERCHANT_REGISTRY_ERRORS: Record<number, string> = {
  1: "Merchant registry đã được khởi tạo trước đó.",
  2: "Merchant registry chưa được khởi tạo.",
  3: "Merchant này đã được đăng ký trước đó.",
  4: "Không tìm thấy merchant này trong registry.",
};

const FACTORY_ERRORS: Record<number, string> = {
  1: "Factory đã được khởi tạo trước đó.",
  2: "Factory chưa được khởi tạo.",
  3: "Factory chưa cấu hình mã wasm cho allocation.",
};

const ALLOCATION_ERRORS: Record<number, string> = {
  1: "Khoản gửi này đã được nạp tiền trước đó.",
  2: "Khoản gửi này chưa được nạp tiền.",
  3: "Số tiền không hợp lệ (phải lớn hơn 0).",
  4: "Hạn dùng của phong bì phải ở tương lai.",
  5: "Quá nhiều phong bì trong một lần gửi.",
  6: "Số tiền vượt quá giới hạn xử lý được (tràn số).",
  7: "Tổng các phong bì vượt quá 70% khoản gửi — phần còn lại phải là tiền tự do.",
  8: "Không tìm thấy phong bì này.",
  9: "Phong bì này đã hết hạn.",
  10: "Số dư phong bì không đủ.",
  11: "Merchant chưa được xác minh đúng loại cho phong bì này.",
  12: "Số dư tiền tự do không đủ.",
  13: "Khoản gửi này đã được hoàn tiền trước đó.",
  14: "Đã quá 24 giờ kể từ lúc gửi, không thể hoàn tiền nữa.",
};

const ERROR_TABLES: Record<ContractName, Record<number, string>> = {
  merchant_registry: MERCHANT_REGISTRY_ERRORS,
  factory: FACTORY_ERRORS,
  allocation: ALLOCATION_ERRORS,
};

/** Ánh xạ mã lỗi (số) của một contract cụ thể sang thông báo tiếng Việt. */
export function mapContractError(code: number, contract: ContractName): string {
  return ERROR_TABLES[contract][code] ?? `Lỗi không xác định từ contract (mã ${code}).`;
}

function toMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    const m = (error as { message?: unknown }).message;
    if (typeof m === "string") return m;
  }
  return "";
}

// stellar-wallets-kit chuẩn hoá lỗi từ mọi module ví (Freighter/xBull/Lobstr/
// Albedo) qua parseError() thành {code, message, ext?} — đã xác minh từ
// source thật của @creit.tech/stellar-wallets-kit@2.5.0. Freighter/Lobstr
// throw Error("<Wallet> is not connected") khi chưa cài đặt/chưa cấp quyền.
const NOT_INSTALLED_PATTERN = /is not connected/i;

// Không có message "user rejected" cố định chung cho mọi ví (mỗi extension
// tự trả message riêng) — dùng khớp từ khoá làm phương án hợp lý. Riêng
// "The user closed the modal." (khi đóng hộp thoại chọn ví của
// StellarWalletsKit mà không chọn ví nào) ĐÃ xác nhận thật từ báo lỗi thật
// của người dùng trên bản demo, không phải suy đoán.
const DECLINED_PATTERN = /declin|reject|denied|cancel|closed the modal/i;

const INSUFFICIENT_BALANCE_PATTERN = /insufficient|balance/i;

// Định dạng lỗi contract chuẩn của Soroban khi simulate/gửi transaction
// thất bại, ví dụ: "HostError: Error(Contract, #1) ...".
const CONTRACT_ERROR_CODE_PATTERN = /Error\(Contract,\s*#(\d+)\)/;

/** Ánh xạ lỗi phát sinh trực tiếp từ thao tác ví (kết nối, ký). */
export function mapWalletError(error: unknown): string {
  const message = toMessage(error);

  if (NOT_INSTALLED_PATTERN.test(message)) {
    return "Không tìm thấy ví hoặc ví chưa được cấp quyền truy cập. Hãy cài đặt/mở khoá ví rồi thử lại.";
  }
  if (DECLINED_PATTERN.test(message)) {
    return "Bạn đã huỷ thao tác trong ví (từ chối ký hoặc đóng hộp thoại).";
  }
  if (message) {
    return `Lỗi ví: ${message}`;
  }
  return "Đã có lỗi không xác định xảy ra với ví. Vui lòng thử lại.";
}

/**
 * Ánh xạ lỗi tổng quát cho một thao tác gọi contract: thử nhận diện lỗi ví
 * (chưa cài/từ chối ký), lỗi số dư không đủ, lỗi mã contract (nếu biết
 * `contract` đang gọi), trước khi rơi về thông báo chung chung.
 */
export function mapError(error: unknown, contract?: ContractName): string {
  const message = toMessage(error);

  if (NOT_INSTALLED_PATTERN.test(message) || DECLINED_PATTERN.test(message)) {
    return mapWalletError(error);
  }

  if (INSUFFICIENT_BALANCE_PATTERN.test(message)) {
    return "Số dư không đủ để thực hiện giao dịch này.";
  }

  const contractErrorMatch = message.match(CONTRACT_ERROR_CODE_PATTERN);
  if (contractErrorMatch && contract) {
    return mapContractError(Number(contractErrorMatch[1]), contract);
  }

  if (message) {
    return `Giao dịch thất bại: ${message}`;
  }
  return "Đã có lỗi không xác định xảy ra. Vui lòng thử lại.";
}
