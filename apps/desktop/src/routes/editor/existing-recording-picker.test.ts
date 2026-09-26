import { describe, expect, it } from "vitest";

import { getExistingRecordingPickerOptions } from "./existing-recording-picker";

describe("existing recording picker", () => {
	it("selects Vexy Screensese project directories on Windows", () => {
		expect(
			getExistingRecordingPickerOptions("windows", "C:\\Vexy Screensese\\recordings"),
		).toEqual({
			defaultPath: "C:\\Vexy Screensese\\recordings",
			directory: true,
			multiple: false,
		});
	});

	it.each(["macos", "linux"] as const)(
		"preserves the filtered file picker on %s",
		(platform) => {
			expect(
				getExistingRecordingPickerOptions(platform, "/Cap/recordings"),
			).toEqual({
				defaultPath: "/Cap/recordings",
				filters: [{ name: "Vexy Screensese Recording", extensions: ["cap"] }],
				multiple: false,
			});
		},
	);
});
