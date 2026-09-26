import { describe, expect, it } from "vitest";
import {
	resolveServerRequestPath,
	shouldUseLocalServerSessionForUrl,
} from "./server-url-routing";

describe("server-url-routing", () => {
	it("keeps production Vexy Screensese Cloud on the hybrid desktop session", () => {
		expect(
			shouldUseLocalServerSessionForUrl(
				"https://screensese.vexy.dev",
				"https://screensese.vexy.dev",
				false,
			),
		).toBe(false);
	});

	it("treats equivalent Vexy Screensese Cloud origins as the same production auth path", () => {
		expect(
			shouldUseLocalServerSessionForUrl(
				"https://screensese.vexy.dev/",
				"https://screensese.vexy.dev",
				false,
			),
		).toBe(false);
	});

	it("uses the local callback session for custom production origins", () => {
		expect(
			shouldUseLocalServerSessionForUrl(
				"https://cap-web-production-7301.up.railway.app",
				"https://screensese.vexy.dev",
				false,
			),
		).toBe(true);
	});

	it("keeps development on the local callback session", () => {
		expect(
			shouldUseLocalServerSessionForUrl(
				"https://screensese.vexy.dev",
				"https://screensese.vexy.dev",
				true,
			),
		).toBe(true);
	});

	it("does not rewrite Vexy Screensese Cloud API requests for the default origin", () => {
		const path = "https://screensese.vexy.dev/api/desktop/user/profile";

		expect(
			resolveServerRequestPath(path, "https://screensese.vexy.dev", "https://screensese.vexy.dev"),
		).toBe(path);
	});

	it("does not rewrite Vexy Screensese Cloud API requests for equivalent origins", () => {
		const path = "https://screensese.vexy.dev/api/desktop/user/profile";

		expect(
			resolveServerRequestPath(path, "https://screensese.vexy.dev/", "https://screensese.vexy.dev"),
		).toBe(path);
	});

	it("rewrites packaged API requests to custom origins", () => {
		expect(
			resolveServerRequestPath(
				"https://screensese.vexy.dev/api/desktop/user/profile?refresh=true#profile",
				"https://cap-web-production-7301.up.railway.app",
				"https://screensese.vexy.dev",
			),
		).toBe(
			"https://cap-web-production-7301.up.railway.app/api/desktop/user/profile?refresh=true#profile",
		);
	});

	it("does not rewrite external API requests", () => {
		const path = "https://screensese.vexy.dev/api/license/activate";

		expect(
			resolveServerRequestPath(
				path,
				"https://cap-web-production-7301.up.railway.app",
				"https://screensese.vexy.dev",
			),
		).toBe(path);
	});
});
