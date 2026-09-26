// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-timeflex.test.ts
import { describe, expect, it, vi } from "vitest";
import { createStore, produce } from "solid-js/store";
import {
	applyPlan,
	askForTimeflex,
	effectiveOverlaps,
	parsePlan,
	tracksInUse,
} from "./vexy-timeflex";

function deferred() {
	let resolve!: () => void;
	const promise = new Promise<void>((r) => {
		resolve = r;
	});
	return { promise, resolve };
}

describe("askForTimeflex", () => {
	it("sees a track added while the save was still in flight, and never runs the exporter", async () => {
		const save = deferred();
		const tracks: string[] = [];
		const run = vi.fn(async () => "plan");
		const asking = askForTimeflex({
			flush: () => save.promise,
			boundToTheEdit: () => tracks,
			revision: () => 1,
			run,
		});
		tracks.push("zooms"); // the user drags a zoom onto the lane during the save
		save.resolve();
		expect(await asking).toEqual({ kind: "refused", bound: ["zooms"] });
		expect(run).not.toHaveBeenCalled();
	});

	it("throws the plan away when the project changed while the exporter worked", async () => {
		let revision = 4;
		const outcome = await askForTimeflex({
			flush: async () => {},
			boundToTheEdit: () => [],
			revision: () => revision,
			run: async () => {
				revision = 5; // an edit lands mid-flight
				return "plan";
			},
		});
		expect(outcome).toEqual({ kind: "stale" });
	});

	it("hands the plan over when nothing moved", async () => {
		const outcome = await askForTimeflex({
			flush: async () => {},
			boundToTheEdit: () => [],
			revision: () => 7,
			run: async () => "plan",
		});
		expect(outcome).toEqual({ kind: "plan", plan: "plan" });
	});
});

// The project as the editor holds it: its own items, with everything the app's types ask of them.
const timeline = () => ({
	segments: [
		{ recordingSegment: 0, start: 0, end: 4, timescale: 1 },
		{ recordingSegment: 0, start: 4, end: 8, timescale: 1 },
	] as unknown[],
	zoomSegments: [{ start: 2, end: 5, amount: 2, mode: { manual: { x: 0.5, y: 1 } }, edgeSnapRatio: 0.25 }],
	captionSegments: [{ id: "c", start: 2, end: 4, text: "hi there", words: [{ text: "hi", start: 2, end: 3 }, { text: "there", start: 3, end: 4 }] }],
	keyboardSegments: [{ id: "k", start: 2, end: 6, displayText: "ab", keys: [{ key: "a", timeOffset: 0 }, { key: "b", timeOffset: 2000 }] }],
	maskSegments: [{ start: 2, end: 8, maskType: "sensitive", keyframes: { position: [{ time: 0, x: 0, y: 0 }, { time: 2, x: 1, y: 1 }], size: [], intensity: [] } }],
	audioSegments: [{ start: 2, end: 5, path: "music.mp3" }],
	transitions: [{ segmentIndex: 1, type: "fade", duration: 0.5 }],
});
const context = () => ({ sources: [8], timeline: timeline() });

const good = {
	protocol: 5,
	origins: [0, 1],
	edit_seconds_before: 7.5,
	edit_seconds_after: 5.5,
	seconds_before: 8,
	seconds_after: 6,
	clips: 2,
	segments: [
		{ recordingSegment: 0, start: 0, end: 4, timescale: 2 },
		{ recordingSegment: 0, start: 4, end: 8, timescale: 1 },
	],
	tracks: {
		zoomSegments: [{ start: 1, end: 3 }],
		captionSegments: [{ start: 1, end: 2, words: [{ start: 1, end: 1.5 }, { start: 1.5, end: 2 }] }],
		keyboardSegments: [{ start: 1, end: 4, keys: [0, 1000] }],
		maskSegments: [{ start: 1, end: 5, frames: { position: [0, 1] } }],
		audioSegments: [{ start: 1, end: 4 }],
	},
	transitions: [1],
	captions: [{ id: "1", start: 1, end: 2, text: "hello", words: [{ text: "hello", start: 1, end: 2 }] }],
};
const plan = (change: Record<string, unknown> = {}) => JSON.stringify({ ...good, ...change });
const withTrack = (name: string, entries: unknown) => plan({ tracks: { ...good.tracks, [name]: entries } });

describe("parsePlan", () => {
	it("takes a plan that fits the recording and the project", () => {
		const parsed = parsePlan(plan(), context());
		expect(parsed.segments).toHaveLength(2);
		expect(parsePlan(plan({ captions: null }), context()).captions).toBeNull();
		expect(tracksInUse(timeline())).toEqual(["zoomSegments", "maskSegments", "captionSegments", "keyboardSegments", "audioSegments"]);
		expect(tracksInUse(null)).toEqual([]);
	});

	it.each([
		["not JSON", "INFO working"],
		["an empty object from an exporter that exits 0", "{}"],
		["an array", "[]"],
		["an older protocol, which carried whole items", plan({ protocol: 2 })],
		["the protocol before transitions and keyframes", plan({ protocol: 3 })],
		["the protocol before origins", plan({ protocol: 4 })],
		["no origins", plan({ origins: undefined })],
		["a clip of the project left out", plan({ origins: [0, 0] })],
		["clips in the wrong order", plan({ origins: [1, 0] })],
		["a clip that comes from nowhere", plan({ origins: [0, 5] })],
		["part of a clip skipped", plan({ segments: [{ ...good.segments[0], start: 1 }, good.segments[1]], seconds_after: 5.5, edit_seconds_after: 5 })],
		["part of a clip played twice", plan({ segments: [good.segments[0], { ...good.segments[1], start: 3 }], seconds_after: 7, edit_seconds_after: 6.5 })],
		["a clip cut short", plan({ segments: [good.segments[0], { ...good.segments[1], end: 6 }], seconds_after: 4, edit_seconds_after: 3.5 })],
		["an edit length that ignores the transition", plan({ edit_seconds_after: 6 })],
		["a present edit length made up by the exporter", plan({ edit_seconds_before: 60 })],
		["a clip stopped 0.2 s early", plan({ segments: [good.segments[0], { ...good.segments[1], end: 7.8 }], seconds_after: 5.8, edit_seconds_after: 5.3 })],
		["a clip stopped 0.06 s early", plan({ segments: [good.segments[0], { ...good.segments[1], end: 7.94 }], seconds_after: 5.94, edit_seconds_after: 5.44 })],
		["a regenerated caption after the end of the recording", plan({ captions: [{ ...good.captions[0], start: 20, end: 22, words: [] }] })],
		["a regenerated caption before the recording", plan({ captions: [{ ...good.captions[0], start: -2, end: 1, words: [] }] })],
		["a regenerated caption word after its caption", plan({ captions: [{ ...good.captions[0], words: [{ text: "hello", start: 1, end: 4 }] }] })],
		["a regenerated caption word before its caption", plan({ captions: [{ ...good.captions[0], words: [{ text: "hello", start: 0.2, end: 2 }] }] })],
		["a transition moved off the clip it led into", plan({ transitions: [0] })],
		["a word outside its caption", withTrack("captionSegments", [{ start: 1, end: 2, words: [{ start: 1, end: 1.5 }, { start: 1.5, end: 4 }] }])],
		["a word before its caption", withTrack("captionSegments", [{ start: 1, end: 2, words: [{ start: 0.2, end: 1.5 }, { start: 1.5, end: 2 }] }])],
		["an item past the transition-shortened end", withTrack("zoomSegments", [{ start: 1, end: 5.9 }])],
		["no word on the transitions", plan({ transitions: undefined })],
		["a transition too many", plan({ transitions: [1, 1] })],
		["a transition into a clip that is not there", plan({ transitions: [2] })],
		["a keyframe missing", withTrack("maskSegments", [{ start: 1, end: 5, frames: { position: [0] } }])],
		["keyframes for a track the mask does not have", withTrack("maskSegments", [{ start: 1, end: 5, frames: { position: [0, 1], size: [0] } }])],
		["no keyframes where the project has them", withTrack("maskSegments", [{ start: 1, end: 5 }])],
		["a keyframe outside its item", withTrack("maskSegments", [{ start: 1, end: 5, frames: { position: [0, 50] } }])],
		["no protocol", plan({ protocol: undefined })],
		["no segments", plan({ segments: [], clips: 0 })],
		["a count that disagrees", plan({ clips: 3 })],
		["a negative duration", plan({ seconds_before: -1 })],
		["a non-finite number", plan().replace('"seconds_after":6', '"seconds_after":1e999')],
		["a cut list that does not add up", plan({ seconds_after: 9 })],
		["a reversed segment", plan({ segments: [{ ...good.segments[0], end: -1 }, good.segments[1]] })],
		["a zero speed", plan({ segments: [{ ...good.segments[0], timescale: 0 }, good.segments[1]] })],
		["a segment of a recording that does not exist", plan({ segments: [{ ...good.segments[0], recordingSegment: 1 }, good.segments[1]] })],
		["a fractional recording number", plan({ segments: [{ ...good.segments[0], recordingSegment: 0.5 }, good.segments[1]] })],
		["a segment with something extra in it", plan({ segments: [{ ...good.segments[0], volume: 9 }, good.segments[1]] })],
		["no word on the other tracks", plan({ tracks: undefined })],
		["a track the project does not use", withTrack("imageSegments", [{ start: 0, end: 1 }])],
		["a track that is not a track", withTrack("segments", [])],
		["a track in use left out", plan({ tracks: { zoomSegments: good.tracks.zoomSegments } })],
		["too few entries for a track", withTrack("zoomSegments", [])],
		["too many entries for a track", withTrack("zoomSegments", [{ start: 1, end: 2 }, { start: 2, end: 3 }])],
		["an entry that carries an item, not times", withTrack("zoomSegments", [{ start: 1, end: 3, amount: 99 }])],
		["a time before the edit", withTrack("zoomSegments", [{ start: -1, end: 3 }])],
		["a time past the end of the new edit", withTrack("zoomSegments", [{ start: 5, end: 60 }])],
		["an end before its start", withTrack("zoomSegments", [{ start: 3, end: 1 }])],
		["a missing word", withTrack("captionSegments", [{ start: 1, end: 2, words: [{ start: 1, end: 2 }] }])],
		["a word with text in it", withTrack("captionSegments", [{ start: 1, end: 2, words: [{ start: 1, end: 1.5, text: "x" }, { start: 1.5, end: 2 }] }])],
		["a word with no time", withTrack("captionSegments", [{ start: 1, end: 2, words: [{}, { start: 1.5, end: 2 }] }])],
		["a missing key", withTrack("keyboardSegments", [{ start: 1, end: 4, keys: [0] }])],
		["a key offset in seconds' clothing, far past its segment", withTrack("keyboardSegments", [{ start: 1, end: 4, keys: [0, 50000] }])],
		["a key offset that is not a number", withTrack("keyboardSegments", [{ start: 1, end: 4, keys: [0, "1000"] }])],
		["captions that are not a list", plan({ captions: "none" })],
		["a caption with a numeric id", plan({ captions: [{ ...good.captions[0], id: 1 }] })],
		["a caption with something extra in it", plan({ captions: [{ ...good.captions[0], fontSize: 900 }] })],
		["a caption word without text", plan({ captions: [{ ...good.captions[0], words: [{ start: 1, end: 2 }] }] })],
		["caption words that are not a list", plan({ captions: [{ ...good.captions[0], words: "hello" }] })],
	])("refuses %s", (_, text) => {
		expect(() => parsePlan(text, context())).toThrow(/cannot be used/);
	});

	it("holds a cut to its own recording: the exact end passes, a moment past it does not, nor does the wrong recording's length", () => {
		const two = (recordingSegment: number, end: number) => ({
			sources: [8, 3],
			timeline: { segments: [{ recordingSegment, start: 0, end, timescale: 1 }] as unknown[] },
		});
		const cut = (recordingSegment: number, end: number, before = end) =>
			JSON.stringify({ ...good, tracks: {}, transitions: [], origins: [0], clips: 1, seconds_after: end, edit_seconds_after: end, edit_seconds_before: before, segments: [{ recordingSegment, start: 0, end, timescale: 1 }] });
		expect(parsePlan(cut(0, 8), two(0, 8)).segments[0].end).toBe(8);
		expect(parsePlan(cut(1, 3), two(1, 3)).segments[0].end).toBe(3);
		expect(() => parsePlan(cut(0, 8.2), two(0, 8.2))).toThrow(/past the end of its recording/);
		expect(() => parsePlan(cut(1, 8), two(1, 8))).toThrow(/past the end of its recording/);
		expect(() => parsePlan(cut(1, 3), two(0, 3))).toThrow(/moved to another recording/);
		// The editor may have rounded a clip's end a little past its media; the exporter brings it
		// back to exactly where the media ends. That is the only case in which a plan may stop short.
		expect(parsePlan(cut(0, 8), two(0, 8.2)).segments[0].end).toBe(8);
		expect(() => parsePlan(cut(0, 7.9, 8), two(0, 8.2))).toThrow(/does not play a clip to its end/);
		const ordinary = { sources: [20, 3], timeline: { segments: [{ recordingSegment: 0, start: 0, end: 8.2, timescale: 1 }] as unknown[] } };
		expect(() => parsePlan(cut(0, 8, 8.2), ordinary)).toThrow(/does not play a clip to its end/);
		expect(parsePlan(cut(0, 8.19, 8.2), { ...ordinary, timeline: { segments: [{ recordingSegment: 0, start: 0, end: 8.2, timescale: 1 }] as unknown[] } }).segments[0].end).toBe(8.19);
	});
});

describe("effectiveOverlaps", () => {
	it("counts a transition as the app does: what was asked, between 0.05 s and half the shorter neighbour", () => {
		const clips = [{ start: 0, end: 4, timescale: 2 }, { start: 5, end: 7, timescale: 1 }, { start: 7, end: 9, timescale: 2 }];
		// The same numbers as the exporter's test of `effective_overlaps`.
		expect([...effectiveOverlaps(clips, [{ segmentIndex: 1, duration: 1 }])]).toEqual([[1, 1]]);
		expect([...effectiveOverlaps(clips, [{ segmentIndex: 2, duration: 9 }])]).toEqual([[2, 0.5]]);
		expect([...effectiveOverlaps(clips, [{ segmentIndex: 1, duration: 0.001 }])]).toEqual([[1, 0.05]]);
		const squeezed = [{ start: 0, end: 0.06, timescale: 1 }, { start: 1, end: 5, timescale: 1 }];
		expect(effectiveOverlaps(squeezed, [{ segmentIndex: 1, duration: 1 }]).size).toBe(0);
		expect(effectiveOverlaps(clips, [{ segmentIndex: 0, duration: 1 }, { segmentIndex: 3, duration: 1 }]).size).toBe(0);
	});
});

describe("applyPlan", () => {
	it("writes only times onto the project's own items, in one store update, which is one history entry", () => {
		const [project, setProject] = createStore({
			timeline: timeline() as ReturnType<typeof timeline> & Record<string, unknown>,
			captions: { segments: [{ id: "old" }] as unknown[], sourceTimed: false },
		});
		let updates = 0;
		const recorded: typeof setProject = ((...args: unknown[]) => {
			updates += 1; // the editor's history records once per call of the setter
			return (setProject as (...a: unknown[]) => void)(...args);
		}) as typeof setProject;
		recorded(produce((draft) => applyPlan(draft, parsePlan(plan(), context()))));
		expect(updates).toBe(1);
		expect(project.timeline.segments).toHaveLength(2);
		expect(project.timeline.zoomSegments[0]).toEqual({ start: 1, end: 3, amount: 2, mode: { manual: { x: 0.5, y: 1 } }, edgeSnapRatio: 0.25 });
		expect(project.timeline.captionSegments[0].words).toEqual([{ text: "hi", start: 1, end: 1.5 }, { text: "there", start: 1.5, end: 2 }]);
		expect(project.timeline.keyboardSegments[0].keys).toEqual([{ key: "a", timeOffset: 0 }, { key: "b", timeOffset: 1000 }]);
		expect(project.captions.segments).toEqual(good.captions);
		expect(project.captions.sourceTimed).toBe(true);
		const mask = project.timeline.maskSegments[0] as { start: number; end: number; maskType: string; keyframes: { position: unknown[] } };
		expect([mask.start, mask.end, mask.maskType]).toEqual([1, 5, "sensitive"]);
		expect(mask.keyframes.position).toEqual([{ time: 0, x: 0, y: 0 }, { time: 1, x: 1, y: 1 }]);
		expect(project.timeline.audioSegments[0]).toEqual({ start: 1, end: 4, path: "music.mp3" });
		expect(project.timeline.transitions).toEqual([{ segmentIndex: 1, type: "fade", duration: 0.5 }]);
	});

	it("leaves captions alone when the plan did not have to move them", () => {
		const [project, setProject] = createStore({
			timeline: timeline() as ReturnType<typeof timeline> & Record<string, unknown>,
			captions: { segments: [{ id: "kept" }] as unknown[], sourceTimed: false },
		});
		setProject(produce((draft) => applyPlan(draft, parsePlan(plan({ captions: null }), context()))));
		expect(project.captions.segments).toEqual([{ id: "kept" }]);
		expect(project.captions.sourceTimed).toBe(false);
	});

	it("a refused plan changes nothing: parsing comes first and throws", () => {
		const [project, setProject] = createStore({ timeline: timeline() as ReturnType<typeof timeline> & Record<string, unknown>, captions: null });
		const before = JSON.stringify(project);
		expect(() => setProject(produce((draft) => applyPlan(draft, parsePlan(withTrack("zoomSegments", [{ start: 1, end: 3, amount: 99 }]), context()))))).toThrow();
		expect(JSON.stringify(project)).toBe(before);
	});
});
