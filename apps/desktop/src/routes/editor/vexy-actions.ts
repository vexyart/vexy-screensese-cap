// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-actions.ts
//
// What the Vexy menu does, apart from the component that draws it, with everything it touches
// handed in: the editor's store, its save and its revision, the bridge to the exporter, the save
// dialog, the file manager, the toasts. So the whole path of each action can be run in a test
// against a real store and a stand-in exporter: what is asked of the exporter and when, what
// reaches the project, what one Undo takes back, and that a failure changes nothing.

import { produce } from "solid-js/store";
import { applyPlan, askForTimeflex, parsePlan, type TimeflexPlan } from "./vexy-timeflex";

type Timeline = { segments: unknown[] } & Record<string, unknown>;
type Project = {
	timeline?: Timeline | null;
	captions?: { segments: unknown[]; sourceTimed?: boolean } | null;
};

export type Editor = {
	project: Project;
	/** The editor's store setter: one call is one entry in its history. */
	setProject: (change: (draft: Project) => void) => void;
	flush: () => Promise<unknown>;
	revision: () => number;
	/** Seconds of source in each recording segment. */
	sources: number[];
	/** The bundle's path, for naming an export after it. */
	path: string;
};

export type World = {
	exporter: (kind: string, output: string | null) => Promise<string>;
	chooseFile: (suggested: string) => Promise<string | null>;
	reveal: (path: string) => Promise<unknown>;
	say: (message: string) => void;
	complain: (message: string) => void;
};

export const CANCELLED = "cancelled";

/** What cannot follow a new cut list. Nothing, today: transitions, timeline audio and keyframes
 * all follow (see the exporter's `retime.py`). Kept as the place for the next thing that cannot. */
export function boundToTheEdit(_timeline: Timeline | null | undefined): string[] {
	return [];
}

export type Outcome = "done" | "refused" | "stale" | "cancelled" | "failed" | "nothing";

/** Any failure, of the exporter or of its plan, is reported and leaves the project as it was. */
async function reported(world: World, what: string, work: () => Promise<Outcome>): Promise<Outcome> {
	try {
		return await work();
	} catch (error) {
		if (String(error) === CANCELLED || (error as Error)?.message === CANCELLED) {
			world.say(`${what} cancelled. Nothing was written.`);
			return "cancelled";
		}
		world.complain(error instanceof Error ? error.message : String(error));
		return "failed";
	}
}

export function timeflex(editor: Editor, world: World): Promise<Outcome> {
	return reported(world, "Timeflex", async () => {
		if (!editor.project.timeline) {
			world.complain("This recording has no timeline yet.");
			return "nothing";
		}
		const outcome = await askForTimeflex<TimeflexPlan>({
			flush: editor.flush,
			boundToTheEdit: () => boundToTheEdit(editor.project.timeline),
			revision: editor.revision,
			run: async () =>
				parsePlan(await world.exporter("timeflex", null), {
					sources: editor.sources,
					timeline: editor.project.timeline,
				}),
		});
		if (outcome.kind === "refused") {
			world.complain(
				`Zooms, text, masks and the other tracks move with a Timeflex cut list, but ${outcome.bound.join(", ")} cannot. Remove them, run Timeflex, and add them again.`,
			);
			return "refused";
		}
		if (outcome.kind === "stale") {
			world.complain(
				"The project changed while Timeflex was working, so its plan no longer fits. Nothing was applied; run it again.",
			);
			return "stale";
		}
		const plan = outcome.plan;
		// One change, so one Undo takes the cut list, the other tracks, the captions and their flag back.
		editor.setProject(produce((draft: Project) => applyPlan(draft, plan)));
		const saved = plan.edit_seconds_before - plan.edit_seconds_after;
		world.say(
			`Timeflex: ${plan.clips} clips, ${Math.abs(saved).toFixed(1)} s ${saved >= 0 ? "shorter" : "longer"}. Undo brings the old cut list back.`,
		);
		return "done";
	});
}

export function suggestedName(path: string, kind: "burn" | "overlay"): string {
	const name = path.split(/[\\/]/).pop() || "recording";
	const suffix = kind === "burn" ? "with keys and captions" : "overlay";
	return `${name.replace(/\.cap$/, "")} (${suffix}).mp4`;
}

export function render(editor: Editor, world: World, kind: "burn" | "overlay"): Promise<Outcome> {
	return reported(world, kind === "burn" ? "Burn" : "Overlay", async () => {
		const output = await world.chooseFile(suggestedName(editor.path, kind));
		if (!output) return "nothing";
		await editor.flush(); // the exporter reads the project from disk
		const written = await world.exporter(kind, output);
		world.say("Done. Showing it in the file manager.");
		// What the exporter says it wrote, which is the file chosen unless it had reason to differ.
		await world.reveal(written || output);
		return "done";
	});
}
