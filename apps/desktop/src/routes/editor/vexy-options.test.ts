// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-options.test.ts
import { describe, expect, it } from "vitest";
import {
	layerOn,
	parseSettings,
	signalsOf,
	toSave,
	withLayer,
	withPreset,
	withRange,
	withSignal,
} from "./vexy-options";

const printed = JSON.stringify({
	path: "/r/Demo.cap/screensese.toml",
	saved: true,
	options: { preset: "tutorial", linger: 1.25, keys: false },
	timeflex: { signals: "pointer,mic" },
	presets: ["tutorial", "minimal", "shortcuts"],
});

const sent = (settings: Parameters<typeof toSave>[0]) => {
	const text = toSave(settings);
	expect(text.startsWith("json:")).toBe(true);
	return text.slice(5);
};

describe("the bundle's settings in the editor", () => {
	it("reads what the exporter prints", () => {
		const settings = parseSettings(printed);
		expect(settings.saved).toBe(true);
		expect(layerOn(settings, "keys")).toBe(false);
		expect(layerOn(settings, "clicks")).toBe(true);
		expect(layerOn(settings, "captions", ["captions"])).toBe(false);
		expect(signalsOf(settings)).toEqual(["pointer", "mic"]);
	});

	it.each([
		["not JSON", "Traceback"],
		["no options", JSON.stringify({ timeflex: {}, presets: [] })],
		["a nested option", JSON.stringify({ options: { keys: { on: true } }, timeflex: {}, presets: [] })],
		["presets that are not names", JSON.stringify({ options: {}, timeflex: {}, presets: [1] })],
	])("refuses %s", (_, text) => {
		expect(() => parseSettings(text)).toThrow(/could not be read/);
	});

	it("changes one thing and keeps what it does not know about", () => {
		const settings = parseSettings(printed);
		const changed = withRange(withSignal(withLayer(settings, "keys", true), "keys", true), "0.9..2");
		expect(JSON.parse(sent(changed))).toEqual({
			options: { preset: "tutorial", linger: 1.25, keys: true },
			timeflex: { signals: "pointer,keys,mic", range: "0.9..2" },
		});
		expect(settings.options.keys).toBe(false); // the original is not touched
	});

	it("takes a preset away without touching the rest, and never switches the last signal off", () => {
		const settings = parseSettings(printed);
		expect(JSON.parse(sent(withPreset(settings, null))).options).toEqual({ linger: 1.25, keys: false });
		expect(JSON.parse(sent(withPreset(settings, "minimal"))).options.preset).toBe("minimal");
		const one = withSignal(withSignal(settings, "mic", false), "pointer", false);
		expect(signalsOf(one)).toEqual(["pointer"]);
	});

	it("round-trips: what is saved is what is read back", () => {
		const settings = withLayer(parseSettings(printed), "clicks", false);
		const again = parseSettings(JSON.stringify({ ...JSON.parse(sent(settings)), saved: true, presets: settings.presets }));
		expect(again.options).toEqual(settings.options);
		expect(again.timeflex).toEqual(settings.timeflex);
	});
});
