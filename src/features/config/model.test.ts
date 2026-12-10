import {
  addOp,
  diffLines,
  parseLine,
  parseStruct,
  readSections,
  setStructField,
  splitLines,
  withValue,
} from "./model";

const FILE = [
  "; Covert Infiltration",
  "[CovertInfiltration.X2Helper_Infiltration]",
  "; Hours a squad needs to get in",
  "BaseHours = 96",
  'Limits=(Min=2, Max=(Soft=6,Hard="8, or so"))',
  "!Units=ClearArray",
  "+Units=Sectoid",
  "-Units=Viper",
  "this line means nothing",
  "",
  "[Engine.Other]",
  "Tag=A",
  "Tag=B",
].join("\r\n");

describe("parseLine", () => {
  it("reads operators, keys and values", () => {
    expect(parseLine("  +Units=Sectoid ")).toEqual({
      kind: "entry",
      indent: "  ",
      op: "+",
      key: "Units",
      value: "Sectoid",
    });
    expect(parseLine("Arr[2] = 5")).toMatchObject({ kind: "entry", key: "Arr[2]", value: "5" });
  });

  it("tells comments, sections and unreadable lines apart", () => {
    expect(parseLine("// note")).toEqual({ kind: "comment", text: "note" });
    expect(parseLine("[A.B]")).toEqual({ kind: "section", name: "A.B" });
    expect(parseLine("no equals here")).toEqual({ kind: "text" });
    expect(parseLine("   ")).toEqual({ kind: "blank" });
  });
});

describe("parseStruct", () => {
  it("splits fields at the top level only", () => {
    const fields = parseStruct('(Min=2, Max=(Soft=6,Hard="8, or so"))');
    expect(fields?.map((field) => [field.name, field.value])).toEqual([
      ["Min", "2"],
      ["Max", '(Soft=6,Hard="8, or so")'],
    ]);
  });

  it("refuses plain arrays and unbalanced text", () => {
    expect(parseStruct("(1,2,3)")).toBeNull();
    expect(parseStruct("(A=1")).toBeNull();
    expect(parseStruct("plain")).toBeNull();
  });

  it("changes one field and keeps the rest of the text", () => {
    const value = "(Min=2, Max=6)";
    const [min] = parseStruct(value) ?? [];
    expect(min && setStructField(value, min, "10")).toBe("(Min=10, Max=6)");
  });
});

describe("readSections", () => {
  const sections = readSections(splitLines(FILE).lines);

  it("groups settings under their section with the comment above them", () => {
    expect(sections.map((section) => section.name)).toEqual([
      "CovertInfiltration.X2Helper_Infiltration",
      "Engine.Other",
    ]);
    expect(sections[0]?.items[0]).toMatchObject({
      kind: "value",
      key: "BaseHours",
      value: "96",
      comment: "Hours a squad needs to get in",
    });
    expect(sections[0]?.textLines).toBe(1);
  });

  it("shows structs as fields and repeated or operated keys as lists", () => {
    const [, struct, list] = sections[0]?.items ?? [];
    expect(struct).toMatchObject({ kind: "value", key: "Limits" });
    expect(struct?.kind === "value" && struct.fields?.length).toBe(2);
    expect(list).toMatchObject({ kind: "list", key: "Units", clears: true });
    expect(list?.kind === "list" && list.entries.map((entry) => entry.op)).toEqual(["+", "-"]);
    expect(sections[1]?.items[0]).toMatchObject({ kind: "list", key: "Tag" });
  });
});

describe("editing", () => {
  it("rewrites only the value of a line", () => {
    expect(withValue("  +Units=Sectoid", "Muton")).toBe("  +Units=Muton");
    expect(withValue("BaseHours = 96", "72")).toBe("BaseHours=72");
    expect(withValue("; note", "x")).toBe("; note");
  });

  it("adds list entries the way the list already writes them", () => {
    expect(addOp([{ line: 0, op: ".", value: "" }])).toBe(".");
    expect(addOp([{ line: 0, op: "", value: "" }])).toBe("");
    expect(addOp([{ line: 0, op: "-", value: "" }])).toBe("+");
  });
});

describe("diffLines", () => {
  it("counts a changed line once and marks it", () => {
    const diff = diffLines(["a", "b", "c"], ["a", "B", "c"]);
    expect(diff.count).toBe(1);
    expect([...diff.changed]).toEqual([1]);
  });

  it("counts added and removed lines", () => {
    expect(diffLines(["a", "b", "c"], ["a", "c"]).count).toBe(1);
    const added = diffLines(["a", "c"], ["a", "b", "x", "c"]);
    expect(added.count).toBe(2);
    expect([...added.changed]).toEqual([1, 2]);
  });

  it("finds nothing in equal files", () => {
    expect(diffLines(["a"], ["a"])).toEqual({ changed: new Set(), count: 0 });
  });
});
