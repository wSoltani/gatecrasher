import { bytes, date, day, fileName, installLabel, list, plural, time, wordJoins } from "./format";

const at = (year: number, month: number, dayOfMonth: number, hour = 12, minute = 0) =>
  new Date(year, month - 1, dayOfMonth, hour, minute).getTime() / 1000;

describe("bytes", () => {
  it("never shows less than kilobytes", () => {
    expect(bytes(0)).toBe("0 KB");
    expect(bytes(200 * 1024)).toBe("200 KB");
  });

  it("keeps one decimal under a hundred", () => {
    expect(bytes(10.74 * 1024 ** 2)).toBe("10.7 MB");
    expect(bytes(2.3 * 1024 ** 3)).toBe("2.3 GB");
  });

  it("moves up a unit before four digits", () => {
    expect(bytes(999 * 1024)).toBe("999 KB");
    expect(bytes(1000 * 1024)).toBe("1 MB");
    expect(bytes(512 * 1024 ** 2)).toBe("512 MB");
  });
});

describe("dates", () => {
  const now = new Date(2026, 11, 9, 14, 30);

  it("names recent days", () => {
    expect(day(at(2026, 12, 9, 0, 5), now)).toBe("Today");
    expect(day(at(2026, 12, 8, 23, 55), now)).toBe("Yesterday");
    expect(day(at(2026, 12, 4), now)).toBe("5 days ago");
  });

  it("uses the date after a week", () => {
    expect(day(at(2026, 12, 2), now)).toBe("2 Dec 2026");
    expect(date(at(2026, 1, 31))).toBe("31 Jan 2026");
  });

  it("pads the time", () => {
    expect(time(at(2026, 12, 9, 9, 5))).toBe("09:05");
  });
});

describe("words", () => {
  it("counts things", () => {
    expect(plural(1, "mod")).toBe("1 mod");
    expect(plural(0, "mod")).toBe("0 mods");
    expect(plural(14, "archive")).toBe("14 archives");
  });

  it("joins lists the way a sentence does", () => {
    expect(list([])).toBe("");
    expect(list(["A"])).toBe("A");
    expect(list(["A", "B"])).toBe("A and B");
    expect(list(["A", "B", "C"])).toBe("A, B and C");
  });

  it("takes the last part of a Windows or POSIX path", () => {
    expect(fileName("C:\\Games\\XCOM2\\XComGame\\Mods\\EvacAll")).toBe("EvacAll");
    expect(fileName("/home/commander/mods/EvacAll/")).toBe("EvacAll");
    expect(fileName("XComGame.ini")).toBe("XComGame.ini");
  });

  it("joins a store and its folder with a dash", () => {
    expect(installLabel({ store: "epic", root: "C:\\Games\\XCOM2" })).toBe(
      "Epic – C:\\Games\\XCOM2",
    );
  });
});

describe("wordJoins", () => {
  it("splits squashed names where their words join", () => {
    expect(wordJoins("X2WOTCCommunityPromotionScreen")).toEqual([
      "X2",
      "WOTC",
      "Community",
      "Promotion",
      "Screen",
    ]);
    expect(wordJoins("WOTC_ExtendedInfo")).toEqual(["WOTC_", "Extended", "Info"]);
    expect(wordJoins("LW_Tuning_")).toEqual(["LW_", "Tuning_"]);
  });

  it("leaves ordinary names whole", () => {
    expect(wordJoins("Covert Infiltration")).toEqual(["Covert Infiltration"]);
  });
});
