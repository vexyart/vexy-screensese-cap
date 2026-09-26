// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-actions.test.ts
//
// The editor's bridge to the exporter, end to end but for the two ends: a real Solid store with a
// history as the editor keeps one (an entry per call of the setter), and a stand-in exporter that
// answers what the real one prints.
import { createStore, unwrap } from "solid-js/store";
import { describe, expect, it, vi } from "vitest";
import { boundToTheEdit, type Editor, render, suggestedName, timeflex, type World } from "./vexy-actions";

const plan = {
	protocol: 5,
	transitions: [] as number[],
	origins: [0, 0],
	edit_seconds_before: 8,
	edit_seconds_after: 6,
	seconds_before: 8,
	seconds_after: 6,
	clips: 2,
	segments: [
		{ recordingSegment: 0, start: 0, end: 4, timescale: 2 },
		{ recordingSegment: 0, start: 4, end: 8, timescale: 1 },
	],
	tracks: { zoomSegments: [{ start: 1, end: 3 }] },
	captions: [{ id: "1", start: 1, end: 2, text: "hello" }],
};

function editorWith(extra: Record<string, unknown> = {}) {
	const [project, set] = createStore({
		timeline: {
			segments: [{ recordingSegment: 0, start: 0, end: 8, timescale: 1 }] as unknown[],
			zoomSegments: [{ start: 2, end: 5, amount: 2, mode: "auto" }] as unknown[],
			...extra,
		} as { segments: unknown[] } & Record<string, unknown>,
		captions: { segments: [{ id: "old", start: 3, end: 4, text: "hello" }] as unknown[], sourceTimed: false },
	});
	const history: string[] = [];
	const order: string[] = [];
	let revision = 0;
	const editor: Editor = {
		project,
		setProject: (change) => {
			history.push(JSON.stringify(unwrap(project)));
			revision += 1;
			set(change as never);
		},
		flush: async () => void order.push("flush"),
		revision: () => revision,
		sources: [8],
		path: "/recordings/Talk.cap",
	};
	const undo = () => set(JSON.parse(history.pop() as string));
	const edit = () => {
		revision += 1;
	};
	return { editor, project, history, order, undo, edit };
}

function worldWith(answer: (kind: string, output: string | null) => Promise<string> | string, order: string[] = []) {
	const said: string[] = [];
	const complaints: string[] = [];
	const revealed: string[] = [];
	const world: World = {
		exporter: vi.fn(async (kind, output) => {
			order.push(`exporter:${kind}`);
			return answer(kind, output);
		}),
		chooseFile: vi.fn(async () => "/out/talk.mp4"),
		reveal: async (path) => void revealed.push(path),
		say: (message) => void said.push(message),
		complain: (message) => void complaints.push(message),
	};
	return { world, said, complaints, revealed };
}

describe("Timeflex from the editor", () => {
	it("saves first, asks the exporter, applies the plan as one change, and one Undo takes it all back", async () => {
		const { editor, project, history, order, undo } = editorWith();
		const before = JSON.stringify(unwrap(project));
		const { world, said } = worldWith(() => JSON.stringify(plan), order);
		expect(await timeflex(editor, world)).toBe("done");
		expect(order).toEqual(["flush", "exporter:timeflex"]);
		expect(history).toHaveLength(1);
		expect(project.timeline.segments).toHaveLength(2);
		expect((project.timeline.zoomSegments as unknown[])[0]).toEqual({ start: 1, end: 3, amount: 2, mode: "auto" });
		expect(project.captions.sourceTimed).toBe(true);
		expect(said[0]).toMatch(/2 clips, 2\.0 s shorter/);
		undo();
		expect(JSON.stringify(unwrap(project))).toBe(before);
	});

	it.each([
		["the exporter fails", () => Promise.reject(new Error("screensese failed: no such bundle")), /no such bundle/],
		["the exporter is not installed", () => Promise.reject("The screensese exporter is not installed."), /not installed/],
		["its plan is from an older exporter", () => JSON.stringify({ ...plan, protocol: 4 }), /protocol 4/],
		["its plan forgets the project's zoom", () => JSON.stringify({ ...plan, tracks: {} }), /does not answer for each/],
		["its plan plays the recording twice", () => JSON.stringify({ ...plan, segments: [plan.segments[0], { ...plan.segments[1], start: 0 }], seconds_after: 10, edit_seconds_after: 10 }), /skips, repeats or reorders/],
		["its plan carries an item instead of times", () => JSON.stringify({ ...plan, tracks: { zoomSegments: [{ start: 1, end: 3, amount: 99 }] } }), /more than times/],
	])("changes nothing when %s", async (_, answer, message) => {
		const { editor, project, history } = editorWith();
		const before = JSON.stringify(unwrap(project));
		const { world, complaints } = worldWith(answer as never);
		expect(await timeflex(editor, world)).toBe("failed");
		expect(complaints[0]).toMatch(message);
		expect(history).toHaveLength(0);
		expect(JSON.stringify(unwrap(project))).toBe(before);
	});

	it("throws the plan away when the project was edited while the exporter worked", async () => {
		const { editor, project, history, edit } = editorWith();
		const before = JSON.stringify(unwrap(project));
		const { world, complaints } = worldWith(() => {
			edit();
			return JSON.stringify(plan);
		});
		expect(await timeflex(editor, world)).toBe("stale");
		expect(complaints[0]).toMatch(/changed while Timeflex was working/);
		expect(history).toHaveLength(0);
		expect(JSON.stringify(unwrap(project))).toBe(before);
	});

	it("carries a transition over with the rest, where it used to refuse", async () => {
		const { editor, project, history } = editorWith({
			segments: [
				{ recordingSegment: 0, start: 0, end: 4, timescale: 1 },
				{ recordingSegment: 0, start: 4, end: 8, timescale: 1 },
			],
			transitions: [{ segmentIndex: 1, type: "fade", duration: 0.5 }],
		});
		const moved = { ...plan, transitions: [1], origins: [0, 1], edit_seconds_before: 7.5, edit_seconds_after: 5.5 };
		const { world, said } = worldWith(() => JSON.stringify(moved));
		expect(boundToTheEdit(editor.project.timeline)).toEqual([]);
		expect(await timeflex(editor, world)).toBe("done");
		expect(history).toHaveLength(1);
		expect(project.timeline.transitions).toEqual([{ segmentIndex: 1, type: "fade", duration: 0.5 }]);
		expect(said[0]).toMatch(/2\.0 s shorter/); // 7.5 s to 5.5 s, as the app counts an edit with a transition
	});

	it("says so when a cancel comes back, and changes nothing", async () => {
		const { editor, history } = editorWith();
		const { world, said, complaints } = worldWith(() => Promise.reject("cancelled"));
		expect(await timeflex(editor, world)).toBe("cancelled");
		expect(said).toEqual(["Timeflex cancelled. Nothing was written."]);
		expect(complaints).toEqual([]);
		expect(history).toHaveLength(0);
	});
});

describe("exports from the editor", () => {
	it("asks where, saves the project, runs the exporter on that file, and reveals exactly what it wrote", async () => {
		const { editor, order } = editorWith();
		const { world, revealed } = worldWith(() => "/out/talk.mp4", order);
		expect(await render(editor, world, "burn")).toBe("done");
		expect(world.chooseFile).toHaveBeenCalledWith("Talk (with keys and captions).mp4");
		expect(order).toEqual(["flush", "exporter:burn"]);
		expect(world.exporter).toHaveBeenCalledWith("burn", "/out/talk.mp4");
		expect(revealed).toEqual(["/out/talk.mp4"]);
		expect(suggestedName("C:\\\\rec\\\\Demo.cap", "overlay")).toBe("Demo (overlay).mp4");
	});

	it("does nothing at all when the dialog is dismissed", async () => {
		const { editor, order } = editorWith();
		const { world, revealed } = worldWith(() => "never");
		world.chooseFile = async () => null;
		expect(await render(editor, world, "overlay")).toBe("nothing");
		expect(order).toEqual([]);
		expect(revealed).toEqual([]);
	});

	it("reveals nothing when the export failed or was cancelled", async () => {
		for (const [reason, outcome] of [[new Error("ffmpeg failed"), "failed"], ["cancelled", "cancelled"]] as const) {
			const { editor } = editorWith();
			const { world, revealed } = worldWith(() => Promise.reject(reason));
			expect(await render(editor, world, "burn")).toBe(outcome);
			expect(revealed).toEqual([]);
		}
	});
});
