import { expect, it } from "vitest";

import { channelOf } from "./channel";
import type { Settings } from "./types";

it("follows Beta until 1.0.0, then the channel that was picked", () => {
  const settings = { channel: "stable" } as Settings;
  expect(channelOf(settings, "1.0.0-rc.4")).toBe("beta");
  expect(channelOf(settings, "1.0.0")).toBe("stable");
  expect(channelOf(settings, "1.1.0-beta.1")).toBe("stable");
});
