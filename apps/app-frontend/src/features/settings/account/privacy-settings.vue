<script setup lang="ts">
import { ShieldIcon } from '@modrinth/assets'
import { defineMessages, useVIntl } from '@modrinth/ui'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	privacyTitle: {
		id: 'app.settings.privacy.fewrinth.title',
		defaultMessage: 'Privacy in Fewrinth',
	},
	privacyDescription: {
		id: 'app.settings.privacy.fewrinth.description',
		defaultMessage:
			'Fewrinth is built to stay private by default. Analytics, telemetry, error tracking, ads, and Discord Rich Presence are permanently removed at build time.',
	},
	telemetryTitle: {
		id: 'app.settings.privacy.telemetry.title',
		defaultMessage: 'Telemetry & crash reporting',
	},
	telemetryStatus: {
		id: 'app.settings.privacy.fewrinth.telemetry.status',
		defaultMessage: 'Permanently disabled — no PostHog, Sentry, or installation IDs are sent.',
	},
	adsTitle: {
		id: 'app.settings.privacy.fewrinth.ads.title',
		defaultMessage: 'Ads & third-party trackers',
	},
	adsStatus: {
		id: 'app.settings.privacy.fewrinth.ads.status',
		defaultMessage: 'Permanently removed — no ad windows, consent trackers, or Intercom scripts.',
	},
	discordTitle: {
		id: 'app.settings.privacy.discord-rich-presence.title',
		defaultMessage: 'Discord Rich Presence',
	},
	discordStatus: {
		id: 'app.settings.privacy.fewrinth.discord.status',
		defaultMessage:
			'Disabled in the launcher. Mods installed inside an instance may still provide their own integration.',
	},
})
</script>

<template>
	<div class="flex flex-col gap-5">
		<div
			class="flex items-start gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
		>
			<div
				class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-brand-highlight text-brand"
			>
				<ShieldIcon class="size-5" aria-hidden="true" />
			</div>
			<div class="flex flex-col gap-1">
				<h2 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.privacyTitle) }}
				</h2>
				<p class="m-0 text-sm leading-relaxed text-secondary">
					{{ formatMessage(messages.privacyDescription) }}
				</p>
			</div>
		</div>

		<div class="flex flex-col gap-3">
			<div class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4">
				<h3 class="m-0 text-base font-semibold text-contrast">
					{{ formatMessage(messages.telemetryTitle) }}
				</h3>
				<p class="m-0 mt-1 text-sm text-secondary">
					{{ formatMessage(messages.telemetryStatus) }}
				</p>
			</div>

			<div class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4">
				<h3 class="m-0 text-base font-semibold text-contrast">
					{{ formatMessage(messages.adsTitle) }}
				</h3>
				<p class="m-0 mt-1 text-sm text-secondary">
					{{ formatMessage(messages.adsStatus) }}
				</p>
			</div>

			<div class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4">
				<h3 class="m-0 text-base font-semibold text-contrast">
					{{ formatMessage(messages.discordTitle) }}
				</h3>
				<p class="m-0 mt-1 text-sm text-secondary">
					{{ formatMessage(messages.discordStatus) }}
				</p>
			</div>
		</div>
	</div>
</template>
