import { describe, expect, it } from "vitest";

import { mapContractError, mapError, mapWalletError } from "./errors";

describe("mapContractError", () => {
  it("ánh xạ đúng mã lỗi campaign", () => {
    expect(mapContractError(1, "campaign")).toBe(
      "Số tiền đóng góp không hợp lệ (phải lớn hơn 0).",
    );
    expect(mapContractError(6, "campaign")).toBe(
      "Quỹ của chiến dịch này đã được rút trước đó.",
    );
  });

  it("ánh xạ đúng mã lỗi registry và factory (không lẫn giữa 2 contract)", () => {
    expect(mapContractError(1, "registry")).toBe(
      "Registry đã được khởi tạo trước đó.",
    );
    expect(mapContractError(3, "factory")).toBe(
      "Chưa cấu hình mã wasm cho campaign trên registry.",
    );
  });

  it("trả về thông báo mặc định cho mã lỗi không xác định", () => {
    expect(mapContractError(999, "campaign")).toContain("999");
  });
});

describe("mapWalletError — ví chưa cài", () => {
  it("nhận diện Freighter chưa cài/chưa cấp quyền", () => {
    const message = mapWalletError(new Error("Freighter is not connected"));
    expect(message).toContain("Không tìm thấy ví");
  });

  it("nhận diện Lobstr chưa cài/chưa cấp quyền", () => {
    const message = mapWalletError(new Error("Lobstr is not connected"));
    expect(message).toContain("Không tìm thấy ví");
  });
});

describe("mapWalletError — người dùng từ chối ký", () => {
  it.each([
    "User declined access",
    "Transaction signing rejected",
    "User denied the request",
    "Signing was cancelled",
    "The user closed the modal.", // lỗi thật gặp trên bản demo khi đóng hộp thoại chọn ví
  ])("nhận diện các cách diễn đạt từ chối khác nhau: %s", (raw) => {
    expect(mapWalletError(new Error(raw))).toBe(
      "Bạn đã huỷ thao tác trong ví (từ chối ký hoặc đóng hộp thoại).",
    );
  });
});

describe("mapWalletError — dạng lỗi khác nhau (Error, string, object chuẩn hoá của kit)", () => {
  it("chấp nhận lỗi dạng string thô", () => {
    expect(mapWalletError("User rejected")).toBe(
      "Bạn đã huỷ thao tác trong ví (từ chối ký hoặc đóng hộp thoại).",
    );
  });

  it("chấp nhận object {code, message} do parseError() của stellar-wallets-kit trả về", () => {
    expect(mapWalletError({ code: -4, message: "User declined access" })).toBe(
      "Bạn đã huỷ thao tác trong ví (từ chối ký hoặc đóng hộp thoại).",
    );
  });

  it("rơi về thông báo chung khi không nhận diện được", () => {
    expect(mapWalletError(new Error("Something exploded"))).toBe(
      "Lỗi ví: Something exploded",
    );
  });

  it("rơi về thông báo mặc định khi không có message", () => {
    expect(mapWalletError({})).toBe(
      "Đã có lỗi không xác định xảy ra với ví. Vui lòng thử lại.",
    );
  });
});

describe("mapError — số dư không đủ", () => {
  it.each([
    "insufficient balance",
    "balance is not sufficient to spend",
    "Insufficient funds: balance too low",
  ])("nhận diện thông báo số dư: %s", (raw) => {
    expect(mapError(new Error(raw))).toBe(
      "Số dư không đủ để thực hiện giao dịch này.",
    );
  });
});

describe("mapError — tổng hợp", () => {
  it("ưu tiên nhận diện lỗi ví trước khi rơi về lỗi chung", () => {
    expect(mapError(new Error("Freighter is not connected"))).toContain(
      "Không tìm thấy ví",
    );
  });

  it("ánh xạ mã lỗi contract khi biết tên contract đang gọi", () => {
    const raw = new Error(
      "HostError: Error(Contract, #2)\n\nEvent log (newest first):",
    );
    expect(mapError(raw, "campaign")).toBe(
      "Chiến dịch hiện không nhận đóng góp (đã hết hạn hoặc chưa bắt đầu).",
    );
  });

  it("không đoán mã lỗi contract khi không biết contract đang gọi", () => {
    const raw = new Error("HostError: Error(Contract, #2)");
    expect(mapError(raw)).toContain("Giao dịch thất bại");
  });

  it("rơi về thông báo mặc định khi không có thông tin gì", () => {
    expect(mapError(undefined)).toBe(
      "Đã có lỗi không xác định xảy ra. Vui lòng thử lại.",
    );
  });
});
