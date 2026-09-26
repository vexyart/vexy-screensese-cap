// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-options.ts
//
// The editor's side of a bundle's `screensese.toml`: what the exporter's `settings` command prints,
// checked, and the small changes the Vexy menu makes to it. The file belongs to the exporter, which
// checks every write as strictly as every read; this module only has to never send it nonsense
// and never lose what it does not know about (an option set by hand on the command line).

export type VexySettings = {
	saved: boolean;
	options: Record<string, string | number | boolean>;
	timeflex: { signals?: string; range?: string; shortest_pause?: number };
	presets: string[];
};

export const LAYERS = ["keys", "clicks", "captions"] as const;
export const SIGNALS = ["pointer", "keys", "mic", "system", "video"] as const;
export const DEFAULT_SIGNALS = "pointer,keys,mic";
export const RANGES = [
	{ label: "Gentle (0.9x to 2x)", value: "0.9..2" },
	{ label: "Normal (0.8x to 3x)", value: "0.8..3" },
	{ label: "Strong (0.7x to 5x)", value: "0.7..5" },
] as const;
export const DEFAULT_RANGE = "0.8..3";

const scalar = (value: unknown) =>
	typeof value === "string" ||
	typeof value === "boolean" ||
	(typeof value === "number" && Number.isFinite(value));

export function parseSettings(text: string): VexySettings {
	let raw: Record<string, unknown>;
	try {
		raw = JSON.parse(text);
	} catch {
		throw new Error("The exporter's settings could not be read (not JSON).");
	}
	const options = raw?.options as Record<string, unknown> | undefined;
	const timeflex = raw?.timeflex as Record<string, unknown> | undefined;
	const presets = raw?.presets;
	const fine =
		typeof options === "object" &&
		options !== null &&
		Object.values(options).every(scalar) &&
		typeof timeflex === "object" &&
		timeflex !== null &&
		Object.values(timeflex).every(scalar) &&
		Array.isArray(presets) &&
		presets.every((name) => typeof name === "string");
	if (!fine) throw new Error("The exporter's settings could not be read (unexpected shape).");
	return {
		saved: raw.saved === true,
		options: options as VexySettings["options"],
		timeflex: timeflex as VexySettings["timeflex"],
		presets: presets as string[],
	};
}

/** A layer is on unless the file, or the preset it names, says otherwise; the file wins. */
export function layerOn(settings: VexySettings, layer: (typeof LAYERS)[number], presetOff: string[] = []): boolean {
	const own = settings.options[layer];
	return typeof own === "boolean" ? own : !presetOff.includes(layer);
}

export function withLayer(settings: VexySettings, layer: (typeof LAYERS)[number], on: boolean): VexySettings {
	return { ...settings, options: { ...settings.options, [layer]: on } };
}

/** `null` takes the preset away. Options the preset would set are left as the user has them. */
export function withPreset(settings: VexySettings, preset: string | null): VexySettings {
	const { preset: _, ...rest } = settings.options;
	return { ...settings, options: preset === null ? rest : { ...rest, preset } };
}

export function signalsOf(settings: VexySettings): string[] {
	return (settings.timeflex.signals ?? DEFAULT_SIGNALS).split(",").map((s) => s.trim()).filter(Boolean);
}

/** Timeflex needs at least one signal: the last one cannot be switched off. */
export function withSignal(settings: VexySettings, signal: (typeof SIGNALS)[number], on: boolean): VexySettings {
	const chosen = new Set(signalsOf(settings));
	if (on) chosen.add(signal);
	else if (chosen.size > 1) chosen.delete(signal);
	const ordered = SIGNALS.filter((name) => chosen.has(name));
	return { ...settings, timeflex: { ...settings.timeflex, signals: ordered.join(",") } };
}

export function withRange(settings: VexySettings, range: string): VexySettings {
	return { ...settings, timeflex: { ...settings.timeflex, range } };
}

/** What is sent to `screensese settings --set`. */
export function toSave(settings: VexySettings): string {
	// `json:` keeps the exporter's command-line parser from reading this as Python, where `false`
	// is not a word (it arrived as the string "false", which is true).
	return `json:${JSON.stringify({ options: settings.options, timeflex: settings.timeflex })}`;
}
