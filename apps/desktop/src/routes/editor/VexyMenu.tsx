// this_file: tools/overlay/apps/desktop/src/routes/editor/VexyMenu.tsx
//
// The editor's door to the exporter (`screensese`, a separate program): Timeflex, and videos with
// the keystrokes, clicks and captions burnt in or on a key colour. A native menu rather than a
// panel of our own: nothing of upstream's layout is touched, so upstream can move it all about.
//
// The exporter reads the project from disk, and the editor saves it a moment after each change,
// so every request first waits for that save (`flushProjectConfig`): otherwise an edit made a
// quarter of a second ago would be missing from the export.
//
// Timeflex comes back as a plan that is applied here, through the editor's own project store. The
// editor holds the project in memory and saves it when it changes; a cut list written to disk
// behind its back would be overwritten by the next save. Two things keep that honest:
// - The plan is for the project as it was when it was asked for. If the project has changed by the
//   time it arrives (the rest of the editor stays usable meanwhile), it is thrown away.
// - Timeflex replaces the clock every other track counts in. The exporter follows each moment of
//   the old edit down to the source and up into the new one, and the plan carries new times for
//   every item of every other track: zooms, text, masks and camera moves with their keyframes,
//   styles, images, the caption and keyboard tracks, audio on the timeline, and the clip each
//   transition leads into. Times only: they are written onto the editor's own items
//   (`vexy-timeflex.ts` says what is checked before that, and why a plan carries nothing else).

import { CheckMenuItem, Menu, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import { createSignal, onCleanup } from "solid-js";
import toast from "solid-toast";
import { commands } from "~/utils/tauri";
import IconLucideSparkles from "~icons/lucide/sparkles";
import { useEditorContext } from "./context";
import { EditorButton } from "./ui";
import { type Editor, render as runRender, timeflex as runTimeflex, type World } from "./vexy-actions";
import {
	DEFAULT_RANGE,
	LAYERS,
	layerOn,
	parseSettings,
	RANGES,
	SIGNALS,
	signalsOf,
	toSave,
	type VexySettings,
	withLayer,
	withPreset,
	withRange,
	withSignal,
} from "./vexy-options";

export default function VexyMenu() {
	const {
		project,
		setProject,
		editorInstance,
		flushProjectConfig,
		projectRevision,
	} = useEditorContext();
	const [busy, setBusy] = createSignal<string | null>(null);
	const [fraction, setFraction] = createSignal<number | null>(null);

	// The exporter reports how far a render is; the bridge passes it on as an event.
	// Of this window's export only: the bridge sends it to the window that asked.
	const stopListening = getCurrentWindow().listen<number>(
		"vexy-exporter-progress",
		(event) => setFraction(event.payload),
	);
	onCleanup(() => stopListening.then((stop) => stop()));

	const guarded = async (what: string, work: () => Promise<void>) => {
		if (busy()) return;
		setBusy(what);
		try {
			await work();
		} catch (error) {
			if (String(error) === "cancelled") {
				toast(`${what} cancelled. Nothing was written.`);
			} else {
				console.error(`${what} failed:`, error);
				toast.error(String(error), { duration: 10000 });
			}
		} finally {
			setBusy(null);
			setFraction(null);
		}
	};

	// What the actions touch, handed to them (`vexy-actions.ts`), so that the same code runs in tests.
	const editor = (): Editor => ({
		// biome-ignore lint/suspicious/noExplicitAny: read and written as plain data by the actions
		project: project as any,
		// biome-ignore lint/suspicious/noExplicitAny: a produce() over the project store
		setProject: (change) => setProject(change as any),
		flush: flushProjectConfig,
		revision: projectRevision,
		sources: editorInstance.recordings.segments.map((segment) => segment.display.duration),
		path: editorInstance.path,
	});
	const world: World = {
		exporter: (kind, output) => commands.vexyExporter(kind, output),
		chooseFile: (suggested) =>
			save({ defaultPath: suggested, filters: [{ name: "MP4 video", extensions: ["mp4"] }] }),
		reveal: (path) => commands.openFilePath(path),
		say: (message) => void toast.success(message),
		complain: (message) => void toast.error(message, { duration: 12000 }),
	};
	const busyWith = async (what: string, work: () => Promise<unknown>) => {
		if (busy()) return;
		setBusy(what);
		try {
			await work();
		} finally {
			setBusy(null);
			setFraction(null);
		}
	};
	const timeflex = () => busyWith("Timeflex", () => runTimeflex(editor(), world));
	const render = (kind: "burn" | "overlay") =>
		busyWith(kind === "burn" ? "Burn" : "Overlay", () => runRender(editor(), world, kind));

	// The bundle's screensese.toml, which the exporter reads for every render and for Timeflex, from
	// the command line as from here. Each change is saved at once and the file read back.
	const saveSettings = (changed: VexySettings) =>
		guarded("Saving", async () => {
			parseSettings(await commands.vexyExporter("settings-set", toSave(changed)));
		});

	const optionsMenu = async (settings: VexySettings) => {
		const check = (id: string, text: string, checked: boolean, action: () => void) =>
			CheckMenuItem.new({ id, text, checked, action });
		const layers = await Promise.all(
			LAYERS.map((layer) =>
				check(`vexyLayer-${layer}`, `Show ${layer}`, layerOn(settings, layer), () =>
					void saveSettings(withLayer(settings, layer, !layerOn(settings, layer))),
				),
			),
		);
		const current = typeof settings.options.preset === "string" ? settings.options.preset : null;
		const presets = await Promise.all(
			[null, ...settings.presets].map((name) =>
				check(`vexyPreset-${name ?? "none"}`, name ?? "No preset", current === name, () =>
					void saveSettings(withPreset(settings, name)),
				),
			),
		);
		const chosen = signalsOf(settings);
		const signals = await Promise.all(
			SIGNALS.map((signal) =>
				check(`vexySignal-${signal}`, signal, chosen.includes(signal), () =>
					void saveSettings(withSignal(settings, signal, !chosen.includes(signal))),
				),
			),
		);
		const range = settings.timeflex.range ?? DEFAULT_RANGE;
		const ranges = await Promise.all(
			RANGES.map((option) =>
				check(`vexyRange-${option.value}`, option.label, range === option.value, () =>
					void saveSettings(withRange(settings, option.value)),
				),
			),
		);
		const separator = () => PredefinedMenuItem.new({ item: "Separator" });
		return Submenu.new({
			id: "vexyOptions",
			text: "Options for this recording",
			items: [
				...layers,
				await separator(),
				await Submenu.new({ id: "vexyPresets", text: "Preset", items: presets }),
				await separator(),
				await Submenu.new({ id: "vexySignals", text: "Timeflex listens to", items: signals }),
				await Submenu.new({ id: "vexyRanges", text: "Timeflex strength", items: ranges }),
			],
		});
	};

	const open = async () => {
		if (busy()) {
			// While something runs, the button is how it is stopped.
			const stop = await Menu.new({
				id: "vexy-menu-busy",
				items: [
					{
						id: "vexyCancel",
						text: `Cancel ${busy()}`,
						action: () => void commands.vexyExporterCancel(),
					},
				],
			});
			await stop.popup();
			return;
		}
		// Without the exporter there are no options to show; the entries below say why when chosen.
		let options: Awaited<ReturnType<typeof optionsMenu>> | null = null;
		try {
			options = await optionsMenu(parseSettings(await commands.vexyExporter("settings", null)));
		} catch (error) {
			console.warn("Vexy options unavailable:", error);
		}
		const menu = await Menu.new({
			id: "vexy-menu",
			items: [
				...(options ? [options, await PredefinedMenuItem.new({ item: "Separator" })] : []),
				{
					id: "vexyTimeflex",
					text: "Timeflex: slow down where it is busy, hurry where it is not",
					action: () => void timeflex(),
				},
				{
					id: "vexyBurn",
					text: "Export with keystrokes, clicks and captions burnt in…",
					action: () => void render("burn"),
				},
				{
					id: "vexyOverlay",
					text: "Export the overlays alone, on black, for your own editor…",
					action: () => void render("overlay"),
				},
			],
		});
		await menu.popup();
	};

	return (
		<EditorButton
			title="Vexy"
			aria-label="Vexy: Timeflex and overlay exports"
			leftIcon={<IconLucideSparkles class="size-4" />}
			onClick={() => void open()}
		>
			{busy()
				? `${busy()} ${fraction() === null ? "…" : `${Math.round((fraction() ?? 0) * 100)}%`}`
				: "Vexy"}
		</EditorButton>
	);
}
