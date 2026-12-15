import { describe, it, expect } from "vitest";
import { joinTags, timeAgo } from "../lib/format";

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
