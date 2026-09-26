# Modifications

This tree is a modified version of [Cap](https://github.com/CapSoftware/Cap), Copyright (c) 2023-present
Cap Software, Inc., licensed under the AGPLv3 (see `LICENSE`). It is published as
Vexy Screensese by Vexy Art. It is not the original Cap and is not endorsed by Cap Software, Inc.

Built from upstream commit `c2ee42bda0159e51e031356689e00d7ac4d66d11`, capsync fingerprint `0c0fecf1441a`. Generated on 2026-09-21.

The changes are mechanical and reproducible:

1. 2151 files of the hosted web platform and other parts we do not ship were removed.
2. Text substitutions renamed the product and lifted client-side plan limits:

- `workspace-without-infra`: 1 substitutions
- `tsconfig-without-dropped-apps`: 1 substitutions
- `main-window-logo-solid`: 1 substitutions
- `main-window-logo-solid-imports`: 2 substitutions
- `main-window-logo-gpui`: 1 substitutions
- `main-window-plan-badge-gpui-unused`: 1 substitutions
- `main-window-plan-badge-solid`: 1 substitutions
- `main-window-logo-gpui-unused`: 1 substitutions
- `signin-gpui-profile`: 1 substitutions
- `signin-gpui-button`: 1 substitutions
- `signin-gpui-allow-unused`: 1 substitutions
- `signin-solid-profile`: 1 substitutions
- `signin-solid-button`: 1 substitutions
- `default-mode-studio`: 1 substitutions
- `instant-gpui-effective-mode`: 1 substitutions
- `instant-gpui-button`: 1 substitutions
- `instant-gpui-info-card`: 1 substitutions
- `instant-solid-buttons`: 2 substitutions
- `share-link-gpui`: 1 substitutions
- `share-link-gpui-saved-preference`: 1 substitutions
- `share-link-solid-not-offered`: 1 substitutions
- `share-link-solid-never-chosen`: 1 substitutions
- `cli-no-cloud-commands`: 1 substitutions
- `cli-hide-cloud-commands`: 12 substitutions
- `deeplink-pause-resume-in-release`: 4 substitutions
- `keyboard-json-sidecar`: 1 substitutions
- `recordings-no-instant-tab`: 1 substitutions
- `gpui-recordings-no-instant-tab`: 1 substitutions
- `gpui-recordings-tab-test-ids`: 1 substitutions
- `gpui-recordings-tab-test-labels`: 1 substitutions
- `instant-never-deserializes`: 1 substitutions
- `instant-never-stays-in-options`: 1 substitutions
- `instant-overlay-menu-item`: 1 substitutions
- `settings-pages-gpui`: 1 substitutions
- `settings-pages-solid`: 4 substitutions
- `cli-shim-dir`: 1 substitutions
- `cli-shim-name`: 2 substitutions
- `cli-page-text-solid`: 1 substitutions
- `cli-page-text-gpui`: 1 substitutions
- `bundle-identifier`: 65 substitutions
- `deep-link-scheme`: 66 substitutions
- `updater-endpoint`: 1 substitutions
- `cap-so-hosts`: 147 substitutions
- `recording-noun-plural`: 18 substitutions
- `thinking-cap-pun`: 2 substitutions
- `recording-noun-singular`: 6 substitutions
- `product-name`: 1275 substitutions
- `tauri-plan-always-upgraded`: 1 substitutions
- `tauri-is-upgraded`: 1 substitutions
- `tauri-is-upgraded-signed-out`: 1 substitutions
- `gpui-is-upgraded`: 1 substitutions
- `instant-mode-resolution`: 2 substitutions
- `editor-no-organization-dropdown`: 1 substitutions
- `editor-no-organization-import`: 1 substitutions
- `settings-no-server-url`: 1 substitutions
- `export-original-resolution-option`: 1 substitutions
- `export-original-resolution-size`: 1 substitutions
- `export-original-resolution-refresh`: 1 substitutions
- `export-original-resolution-pick`: 1 substitutions
- `export-reveal-file-label-solid`: 1 substitutions
- `export-reveal-file-label-gpui`: 1 substitutions
- `share-screenshot-button`: 1 substitutions
- `share-recordings-overlay-button`: 1 substitutions
- `automations-no-upload-action`: 1 substitutions
- `automations-no-upload-trigger`: 1 substitutions
- `automations-no-upload-templates`: 2 substitutions
- `cloud-off-at-the-request`: 1 substitutions
- `cloud-off-constant`: 1 substitutions
- `share-link-never-loaded`: 1 substitutions
- `share-main-screenshot-card`: 1 substitutions
- `share-main-reupload`: 1 substitutions
- `share-settings-screenshots`: 1 substitutions
- `share-settings-recordings-reupload`: 1 substitutions
- `share-editor-button`: 1 substitutions
- `share-editor-button-import`: 1 substitutions
- `onboarding-no-instant-entry`: 1 substitutions
- `onboarding-studio-slide`: 1 substitutions
- `onboarding-screenshot-slide`: 1 substitutions
- `onboarding-skip-instant-slide`: 1 substitutions
- `onboarding-overview-text`: 1 substitutions
- `onboarding-faq`: 1 substitutions
- `logs-never-uploaded`: 1 substitutions
- `logs-never-uploaded-constant`: 1 substitutions
- `logs-tray-item`: 1 substitutions
- `automations-vexy-template`: 1 substitutions
- `automations-no-instant-trigger`: 1 substitutions
- `automations-command-may-render`: 1 substitutions
- `gpui-toggle-not-drawn`: 1 substitutions
- `gpui-flag-not-honoured`: 2 substitutions
- `gpui-binary-never-found`: 1 substitutions
- `gpui-shared-flag-not-honoured`: 2 substitutions
- `gpui-flag-constant`: 1 substitutions
- `updates-off-tauri`: 1 substitutions
- `updates-off-gpui`: 1 substitutions
- `vexy-zoom-module`: 1 substitutions
- `vexy-zoom-command`: 1 substitutions
- `vexy-zoom-command-registered`: 1 substitutions
- `vexy-zoom-binding`: 1 substitutions
- `vexy-zoom-handler`: 1 substitutions
- `vexy-zoom-context-menu`: 1 substitutions
- `vexy-zoom-prompt-buttons`: 1 substitutions
- `vexy-exporter-module`: 1 substitutions
- `vexy-exporter-command`: 1 substitutions
- `vexy-exporter-command-registered`: 1 substitutions
- `vexy-exporter-binding`: 1 substitutions
- `vexy-menu-mounted`: 1 substitutions
- `vexy-menu-import`: 1 substitutions
- `vexy-capture-module`: 1 substitutions
- `vexy-capture-start`: 1 substitutions
- `vexy-capture-poll`: 1 substitutions
- `vexy-capture-private-keys`: 1 substitutions
- `vexy-capture-flush`: 1 substitutions
- `vexy-capture-final-flush`: 1 substitutions

3. Hand-made patches were applied:

- none
