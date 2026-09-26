// this_file: tools/overlay/apps/desktop/src/routes/editor/vexy-timeflex.ts
//
// The order in which the editor asks for a Timeflex plan, apart from the component so that it can
// be tested. The editor stays usable during both awaits, so:
// - the save is awaited first, and only then is the project looked at: a track added while the
//   save was in flight is seen;
// - the check and the revision are read with no await between them: nothing slips in after the
//   check and before the revision the plan will be held to;
// - a plan that arrives for a project that has moved on is not applied.

export type TimeflexOutcome<Plan> =
	| { kind: "refused"; bound: string[] }
	| { kind: "stale" }
	| { kind: "plan"; plan: Plan };

export async function askForTimeflex<Plan>(editor: {
	flush: () => Promise<unknown>;
	boundToTheEdit: () => string[];
	revision: () => number;
	run: () => Promise<Plan>;
}): Promise<TimeflexOutcome<Plan>> {
	await editor.flush();
	const bound = editor.boundToTheEdit();
	if (bound.length > 0) return { kind: "refused", bound };
	const asked = editor.revision();
	const plan = await editor.run();
	if (editor.revision() !== asked) return { kind: "stale" };
	return { kind: "plan", plan };
}

// What the exporter prints is text from another program: a newer or older exporter, a wrapper
// script, a crash that still exits 0. Two things keep it from harming the project.
//
// The plan carries no items, only times. The editor holds the items (zooms, masks, text...), and
// they already are what its own types say. A plan that carried them back would have to be checked
// against every nested field of nine track types, for ever, as upstream changes them. Carrying
// numbers, there is nothing of the exporter's to trust but numbers, and those are checked
// completely here: against the recording (a cut may not point outside its source), against the
// new edit (nothing may lie outside it), and against the project as it stands (every item of every
// track in use gets exactly one new time, and no other track is touched).
//
// Captions are the one payload: when the project stored them by edit time they have to be
// re-made in source time, and their number can change. Their type is small and is checked whole.

export const PLAN_PROTOCOL = 5;
const TOLERANCE = 0.05; // seconds: rounding between the two programs
const CLIP_END_SLACK = 0.25; // the editor may round a clip's end past its media; the exporter brings it back
const MIN_TRANSITION = 0.05; // the app's MIN_CLIP_TRANSITION_DURATION

/** Tracks timed in seconds of the edit, which the exporter carries over to the new cut list. */
export const RETIMED_TRACKS = [
	"zoomSegments",
	"sceneSegments",
	"maskSegments",
	"textSegments",
	"captionSegments",
	"keyboardSegments",
	"styleSegments",
	"imageSegments",
	"camera3dSegments",
	"audioSegments",
] as const;

/** Where an item keeps keyframes, whose times count in seconds from the item's start. */
const KEYFRAMED: Record<string, string> = { maskSegments: "keyframes", camera3dSegments: "tracks" };

export type PlanSegment = {
	recordingSegment: number;
	start: number;
	end: number;
	timescale: number;
};
export type PlanTimes = {
	start: number;
	end: number;
	words?: { start: number; end: number }[];
	keys?: number[];
	/** Keyframe times per keyframe track, in the project's order. */
	frames?: Record<string, number[]>;
};
export type PlanCaption = {
	id: string;
	start: number;
	end: number;
	text: string;
	words?: { text: string; start: number; end: number }[];
};
export type TimeflexPlan = {
	seconds_before: number;
	seconds_after: number;
	clips: number;
	segments: PlanSegment[];
	tracks: Record<string, PlanTimes[]>;
	/** For each of the project's transitions, in order: the clip of the new cut list it leads into. */
	transitions: number[];
	/** For each new clip: the clip of the project's present cut list it comes from. */
	origins: number[];
	/** The new edit's length as the app counts it, transitions' overlaps taken off. */
	edit_seconds_after: number;
	edit_seconds_before: number;
	captions: PlanCaption[] | null;
};

type Item = { words?: unknown[]; keys?: unknown[] } & Record<string, unknown>;
type Timeline = { segments: unknown[] } & Record<string, unknown>;

/** What the plan must fit. */
export type PlanContext = {
	/** Seconds of source in each recording segment: a cut may name no other, and no later moment. */
	sources: number[];
	/** The project's timeline as it stands: the plan must give every item of every track in use
	 * its new time, and touch nothing else. */
	timeline: Timeline | null | undefined;
};

const finite = (value: unknown): value is number =>
	typeof value === "number" && Number.isFinite(value);

const only = (object: Record<string, unknown>, allowed: string[]) =>
	Object.keys(object).every((key) => allowed.includes(key));

function refuse(why: string): never {
	throw new Error(
		`The exporter's Timeflex plan cannot be used (${why}). Nothing was changed. Is the installed screensese the one that belongs to this app?`,
	);
}

/** Seconds by which clip `n` overlaps the one before it, as the app works it out
 * (`TimelineConfiguration::effective_transition`, and the exporter's `effective_overlaps`). */
export function effectiveOverlaps(
	clips: { start: number; end: number; timescale: number }[],
	transitions: { segmentIndex: number; duration: number }[],
): Map<number, number> {
	const lengths = clips.map((clip) => (clip.end - clip.start) / clip.timescale);
	const out = new Map<number, number>();
	for (const { segmentIndex: index, duration } of transitions) {
		if (!(index > 0 && index < clips.length) || !Number.isFinite(duration) || duration <= 0) continue;
		const most = Math.min(lengths[index - 1], lengths[index]) / 2;
		if (most >= MIN_TRANSITION) out.set(index, Math.min(Math.max(duration, MIN_TRANSITION), most));
	}
	return out;
}

/** The project's non-empty tracks among those a plan carries over. */
export function tracksInUse(timeline: Timeline | null | undefined): string[] {
	return RETIMED_TRACKS.filter((name) => {
		const items = timeline?.[name];
		return Array.isArray(items) && items.length > 0;
	});
}

function checkTimes(name: string, times: unknown, current: Item, latest: number): void {
	const t = times as Record<string, unknown>;
	if (typeof t !== "object" || t === null || !only(t, ["start", "end", "words", "keys", "frames"]))
		refuse(`an entry of ${name} carries more than times`);
	if (!finite(t.start) || !finite(t.end) || t.start < 0 || t.end < t.start || t.end > latest)
		refuse(`an item of ${name} has no real place in the new edit`);
	const words = (t.words ?? []) as Record<string, unknown>[];
	if (!Array.isArray(words) || words.length !== (current.words?.length ?? 0))
		refuse(`${name}: the words do not match the project's`);
	for (const word of words) {
		if (typeof word !== "object" || word === null || !only(word, ["start", "end"]) || !finite(word.start) || !finite(word.end) || word.end < word.start)
			refuse(`${name}: a word has no real place in time`);
		// A word is lit while its caption shows: outside it, it would never be seen.
		if ((word.start as number) < (t.start as number) - TOLERANCE || (word.end as number) > (t.end as number) + TOLERANCE)
			refuse(`${name}: a word lies outside its caption`);
	}
	const keys = (t.keys ?? []) as unknown[];
	const lengthMs = ((t.end as number) - (t.start as number)) * 1000;
	if (!Array.isArray(keys) || keys.length !== (current.keys?.length ?? 0))
		refuse(`${name}: the keys do not match the project's`);
	for (const offset of keys) {
		// Milliseconds from the segment's start, as the app writes them.
		if (!finite(offset) || offset < 0 || offset > lengthMs + 1) refuse(`${name}: a key lies outside its segment`);
	}
	// Keyframes: one time for each the project's item has, track by track, inside the item.
	const held = Object.entries((current[KEYFRAMED[name] ?? ""] as Record<string, unknown> | undefined) ?? {})
		.filter(([, frames]) => Array.isArray(frames) && frames.length > 0) as [string, unknown[]][];
	const frames = (t.frames ?? {}) as Record<string, unknown>;
	if (typeof frames !== "object" || frames === null || Array.isArray(frames) || Object.keys(frames).length !== held.length)
		refuse(`${name}: the keyframes do not match the project's`);
	for (const [track, mine] of held) {
		const given = frames[track];
		if (!Array.isArray(given) || given.length !== mine.length) refuse(`${name}: the keyframes of ${track} do not match the project's`);
		for (const time of given as unknown[]) {
			if (!finite(time) || time < 0 || time > lengthMs / 1000 + TOLERANCE) refuse(`${name}: a keyframe lies outside its item`);
		}
	}
}

export function parsePlan(text: string, context: PlanContext): TimeflexPlan {
	let raw: Record<string, unknown>;
	try {
		raw = JSON.parse(text);
	} catch {
		return refuse("it is not JSON");
	}
	if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return refuse("it is not an object");
	if (raw.protocol !== PLAN_PROTOCOL)
		return refuse(`protocol ${String(raw.protocol)}, expected ${PLAN_PROTOCOL}`);
	if (!finite(raw.seconds_before) || !finite(raw.seconds_after) || raw.seconds_before < 0 || raw.seconds_after <= 0)
		return refuse("durations are missing or impossible");
	if (!Array.isArray(raw.segments) || raw.segments.length === 0) return refuse("it has no segments");
	if (!Number.isInteger(raw.clips) || raw.clips !== raw.segments.length)
		return refuse("the clip count does not match the segments");
	let planned = 0;
	for (const s of raw.segments as Record<string, unknown>[]) {
		if (typeof s !== "object" || s === null || !only(s, ["recordingSegment", "start", "end", "timescale"]))
			return refuse("a segment carries more than a cut");
		const source = Number.isInteger(s.recordingSegment) ? context.sources[s.recordingSegment as number] : undefined;
		if (!finite(source)) return refuse("a segment names a recording that does not exist");
		const real = finite(s.start) && finite(s.end) && finite(s.timescale) && s.start >= 0 && s.end > s.start && s.timescale > 0;
		if (!real) return refuse("a segment is not a real stretch at a real speed");
		if ((s.end as number) > source + TOLERANCE) return refuse("a segment runs past the end of its recording");
		planned += ((s.end as number) - (s.start as number)) / (s.timescale as number);
	}
	if (Math.abs(planned - raw.seconds_after) > TOLERANCE)
		return refuse("the cut list does not add up to the duration it claims");

	// The new cut list must play what the present one plays: every clip of it, whole, once, in
	// order, from the same recording. `origins` says which present clip each new clip comes from;
	// whether that is true is checked here against the project's own cut list.
	const present = (context.timeline?.segments ?? []) as PlanSegment[];
	const cuts = raw.segments as PlanSegment[];
	const origins = raw.origins;
	if (!Array.isArray(origins) || origins.length !== cuts.length) return refuse("it does not say where each clip comes from");
	let next = 0;
	for (let k = 0; k < present.length; k++) {
		const old = present[k];
		const first = next;
		while (next < cuts.length && origins[next] === k) next++;
		if (next === first) return refuse(`clip ${k + 1} of the project is missing from the plan`);
		let reached = old.start;
		for (let n = first; n < next; n++) {
			if (cuts[n].recordingSegment !== (old.recordingSegment ?? 0)) return refuse("a clip was moved to another recording");
			if (Math.abs(cuts[n].start - reached) > TOLERANCE) return refuse("the plan skips, repeats or reorders part of a clip");
			reached = cuts[n].end;
		}
		// To its end, within rounding. One exception: the editor may have rounded a clip's end a
		// frame or two past its media, and the exporter brings such an end back to where the media
		// ends. Then, and only then, the plan may stop short, and it must stop exactly there.
		const media = context.sources[old.recordingSegment ?? 0];
		const wanted = old.end > media && old.end <= media + CLIP_END_SLACK ? media : old.end;
		if (Math.abs(reached - wanted) > TOLERANCE) return refuse("the plan does not play a clip to its end");
	}
	if (next !== cuts.length) return refuse("the plan has clips that come from nowhere in the project");

	// Transitions: each on the first new clip that comes from the clip it led into.
	const mine = ((context.timeline?.transitions as { segmentIndex: number; duration: number }[] | undefined) ?? []);
	const moved = raw.transitions;
	if (!Array.isArray(moved) || moved.length !== mine.length)
		return refuse("the transitions do not match the project's");
	for (let n = 0; n < mine.length; n++) {
		if (moved[n] !== origins.indexOf(mine[n].segmentIndex) || moved[n] < 1)
			return refuse("a transition no longer leads into the clip it led into");
	}
	// The edit's length as the app counts it: transitions pull their clips back over the ones before.
	const overlaps = effectiveOverlaps(cuts, mine.map((transition, n) => ({ ...transition, segmentIndex: moved[n] as number })));
	const total = (all: Map<number, number>) => [...all.values()].reduce((sum, overlap) => sum + overlap, 0);
	const edit = planned - total(overlaps);
	if (!finite(raw.edit_seconds_after) || Math.abs(edit - raw.edit_seconds_after) > TOLERANCE)
		return refuse("the two programs disagree about how long the new edit is");
	// And the present one, which the editor knows better than anyone: what the message about
	// seconds saved is worked out from must not be the exporter's word alone.
	const clamped = present.map((clip) => ({ ...clip, end: Math.min(clip.end, context.sources[clip.recordingSegment ?? 0] ?? clip.end) }));
	const now = clamped.reduce((sum, clip) => sum + (clip.end - clip.start) / clip.timescale, 0) - total(effectiveOverlaps(clamped, mine));
	if (!finite(raw.edit_seconds_before) || Math.abs(now - raw.edit_seconds_before) > TOLERANCE)
		return refuse("the two programs disagree about how long the present edit is");
	const latest = edit + TOLERANCE;

	const tracks = raw.tracks as Record<string, unknown>;
	if (typeof tracks !== "object" || tracks === null || Array.isArray(tracks))
		return refuse("it does not say what became of the other tracks");
	const inUse = tracksInUse(context.timeline);
	for (const name of Object.keys(tracks)) {
		if (!inUse.includes(name)) return refuse(`it wants to change ${name}, which this project does not use`);
	}
	for (const name of inUse) {
		const current = context.timeline?.[name] as Item[];
		const times = tracks[name];
		if (!Array.isArray(times) || times.length !== current.length)
			return refuse(`the project has ${current.length} of ${name} and the plan does not answer for each`);
		times.forEach((entry, index) => checkTimes(name, entry, current[index], latest));
	}

	if (raw.captions !== null) {
		if (!Array.isArray(raw.captions)) return refuse("captions are neither a list nor null");
		for (const c of raw.captions as Record<string, unknown>[]) {
			const ok =
				typeof c === "object" && c !== null && only(c, ["id", "start", "end", "text", "words"]) &&
				typeof c.id === "string" && typeof c.text === "string" &&
				finite(c.start) && finite(c.end) && c.start >= 0 && c.end >= c.start;
			if (!ok) return refuse("a caption is malformed");
			// Re-made captions are in source time: they may lie anywhere in the recordings, and nowhere else.
			const recorded = context.sources.reduce((sum, seconds) => sum + seconds, 0);
			if ((c.end as number) > recorded + TOLERANCE) return refuse("a caption lies after the end of the recording");
			if (c.words !== undefined && !Array.isArray(c.words)) return refuse("a caption's words are not a list");
			for (const w of (c.words ?? []) as Record<string, unknown>[]) {
				const fine = typeof w === "object" && w !== null && only(w, ["text", "start", "end"]) &&
					typeof w.text === "string" && finite(w.start) && finite(w.end) && w.end >= w.start;
				if (!fine) return refuse("a caption word is malformed");
				// As for the caption track: a word is lit while its caption shows.
				if ((w.start as number) < (c.start as number) - TOLERANCE || (w.end as number) > (c.end as number) + TOLERANCE)
					return refuse("a caption word lies outside its caption");
			}
		}
	}
	return raw as unknown as TimeflexPlan;
}

// Applied to the project in one change, so that the editor's history holds one entry and one Undo
// takes the cut list, the other tracks' times, the captions and their flag back together. Meant for
// `setProject(produce((draft) => applyPlan(draft, plan)))`. Only times are written onto the
// project's own items; everything else about them stays as the editor made it.
export function applyPlan(
	draft: {
		timeline?: Timeline | null;
		captions?: { segments: unknown[]; sourceTimed?: boolean } | null;
	},
	plan: TimeflexPlan,
): void {
	if (!draft.timeline) return;
	draft.timeline.segments = plan.segments;
	for (const [name, times] of Object.entries(plan.tracks)) {
		const items = draft.timeline[name] as (Item & { start: number; end: number })[];
		times.forEach((time, index) => {
			const item = items[index];
			item.start = time.start;
			item.end = time.end;
			(time.words ?? []).forEach((word, n) => Object.assign(item.words?.[n] as object, word));
			(time.keys ?? []).forEach((offset, n) => Object.assign(item.keys?.[n] as object, { timeOffset: offset }));
			for (const [track, frames] of Object.entries(time.frames ?? {})) {
				const held = (item[KEYFRAMED[name]] as Record<string, { time: number }[]>)[track];
				frames.forEach((at, n) => {
					held[n].time = at;
				});
			}
		});
	}
	const transitions = (draft.timeline.transitions ?? []) as { segmentIndex: number }[];
	plan.transitions.forEach((index, n) => {
		transitions[n].segmentIndex = index;
	});
	if (plan.captions && draft.captions) {
		draft.captions.segments = plan.captions;
		draft.captions.sourceTimed = true;
	}
}
