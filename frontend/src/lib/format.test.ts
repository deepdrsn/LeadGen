import { describe, it, expect } from "vitest";
import { formatBudget, joinTags, timeAgo } from "../lib/format";

describe("formatBudget", () => {
  it("preserves an explicit currency code instead of prefixing the default", () => {
    expect(formatBudget("NPR 1000", "USD")).toBe("NPR 1000");
  });

  it("preserves explicit currency symbols and ranges", () => {
    expect(formatBudget("$900 - $1200", "NPR")).toBe("$900 - $1200");
  });

  it("formats bare amounts with their currency", () => {
    expect(formatBudget("1000", "NPR")).toBe("NPR 1000");
    expect(formatBudget("1000", "USD")).toBe("$1000");
  });

  it("uses a readable code for currencies without a configured symbol", () => {
    expect(formatBudget("500", "CAD")).toBe("CAD 500");
  });

  it("returns null for empty budget values", () => {
    expect(formatBudget("   ", "USD")).toBeNull();
    expect(formatBudget(null, "USD")).toBeNull();
  });
});

describe("joinTags", () => {
  it("splits and trims comma-separated tags", () => {
    expect(joinTags(" rust, react ,  python ")).toEqual(["rust", "react", "python"]);
  });

  it("returns empty array for null", () => {
    expect(joinTags(null)).toEqual([]);
  });
});

describe("timeAgo", () => {
  it("returns just now for recent timestamps", () => {
    expect(timeAgo(new Date().toISOString())).toBe("just now");
  });

  it("returns dash for null", () => {
    expect(timeAgo(null)).toBe("—");
  });
});
