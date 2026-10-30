<template>
	<ModalWrapper
		ref="loginModal"
		:header="formatMessage(messages.header)"
		:closable="true"
		:show-ad-on-close="false"
	>
		<div class="login-modal-body">
			<div class="login-header">
				<h2>{{ formatMessage(messages.title) }}</h2>
				<p>{{ formatMessage(messages.subtitle) }}</p>
			</div>

			<div class="login-options">
				<div class="login-option microsoft" @click="loginMicrosoft">
					<div class="option-icon">
						<LogInIcon />
					</div>
					<div class="option-content">
						<h3>{{ formatMessage(messages.microsoftTitle) }}</h3>
						<p>{{ formatMessage(messages.microsoftDescription) }}</p>
						<ul class="features-list">
							<li>✓ {{ formatMessage(messages.microsoftFeaturePremiumServers) }}</li>
							<li>✓ {{ formatMessage(messages.microsoftFeatureRealms) }}</li>
							<li>✓ {{ formatMessage(messages.microsoftFeatureSkins) }}</li>
							<li>✓ {{ formatMessage(messages.microsoftFeatureCrossPlatform) }}</li>
						</ul>
					</div>
				</div>

				<div class="divider">
					<span>{{ formatMessage(messages.or) }}</span>
				</div>

				<div class="login-option offline" @click="loginOffline">
					<div class="option-icon">
						<UserIcon />
					</div>
					<div class="option-content">
						<h3>{{ formatMessage(messages.offlineTitle) }}</h3>
						<p>{{ formatMessage(messages.offlineDescription) }}</p>
						<ul class="features-list">
							<li>✓ {{ formatMessage(messages.offlineFeatureSingleplayer) }}</li>
							<li>✓ {{ formatMessage(messages.offlineFeatureLan) }}</li>
							<li>✓ {{ formatMessage(messages.offlineFeatureCrackedServers) }}</li>
							<li>✓ {{ formatMessage(messages.offlineFeatureMods) }}</li>
							<li data-warning="true">⚠ {{ formatMessage(messages.offlineFeatureNoPremium) }}</li>
						</ul>
					</div>
				</div>

				<div class="divider">
					<span>{{ formatMessage(messages.or) }}</span>
				</div>

				<div class="login-option elyby" @click="loginElyBy">
					<div class="option-icon">
						<GlobeIcon />
					</div>
					<div class="option-content">
						<h3>{{ formatMessage(messages.elybyTitle) }}</h3>
						<p>{{ formatMessage(messages.elybyDescription) }}</p>
						<ul class="features-list">
							<li>✓ {{ formatMessage(messages.elybyFeatureSkins) }}</li>
							<li>✓ {{ formatMessage(messages.elybyFeatureElybyServers) }}</li>
							<li>✓ {{ formatMessage(messages.elybyFeatureNoMicrosoft) }}</li>
							<li data-warning="true">⚠ {{ formatMessage(messages.elybyFeatureSomePremium) }}</li>
						</ul>
					</div>
				</div>
			</div>

			<!-- Offline Login Form -->
			<div v-if="showOfflineForm" class="offline-form">
				<h3>{{ formatMessage(messages.offlineFormTitle) }}</h3>
				<div class="input-group">
					<label for="offline-username">{{ formatMessage(messages.usernameLabel) }}</label>
					<input
						id="offline-username"
						v-model="offlineUsername"
						type="text"
						:placeholder="formatMessage(messages.usernamePlaceholder)"
						maxlength="16"
						pattern="\w+"
						@input="validateUsername"
					/>
					<span v-if="usernameError" class="error">{{ usernameError }}</span>
				</div>
				<div class="form-actions">
					<Button color="primary" :disabled="!isUsernameValid" @click="createOfflineAccount">
						<UserIcon />
						{{ formatMessage(messages.createOffline) }}
					</Button>
					<Button @click="showOfflineForm = false">
						<XIcon />
						{{ formatMessage(messages.cancel) }}
					</Button>
				</div>
			</div>

			<!-- Ely.by Login Form -->
			<div v-if="showElyByForm" class="offline-form">
				<h3>{{ formatMessage(messages.elybyFormTitle) }}</h3>
				<div class="input-group">
					<label for="elyby-username">{{ formatMessage(messages.elybyUsernameLabel) }}</label>
					<input
						id="elyby-username"
						v-model="elyByUsername"
						type="text"
						:placeholder="formatMessage(messages.elybyUsernamePlaceholder)"
						autocomplete="username"
					/>
				</div>
				<div class="input-group">
					<label for="elyby-password">{{ formatMessage(messages.elybyPasswordLabel) }}</label>
					<input
						id="elyby-password"
						v-model="elyByPassword"
						type="password"
						:placeholder="formatMessage(messages.elybyPasswordPlaceholder)"
						autocomplete="current-password"
						@keydown.enter="submitElyBy"
					/>
				</div>
				<div v-if="showElyByToken" class="input-group">
					<label for="elyby-token">{{ formatMessage(messages.elybyTokenLabel) }}</label>
					<input
						id="elyby-token"
						v-model="elyByToken"
						type="text"
						inputmode="numeric"
						:placeholder="formatMessage(messages.elybyTokenPlaceholder)"
						maxlength="10"
						@keydown.enter="submitElyBy"
					/>
				</div>
				<span v-if="elyByError" class="error">{{ elyByError }}</span>
				<div class="form-actions">
					<Button color="primary" :disabled="!elyByCanSubmit" @click="submitElyBy">
						<LogInIcon />
						{{ formatMessage(messages.signIn) }}
					</Button>
					<Button @click="showElyByForm = false">
						<XIcon />
						{{ formatMessage(messages.cancel) }}
					</Button>
				</div>
			</div>

			<div v-if="isLoading" class="loading-state">
				<SpinnerIcon class="animate-spin" />
				<p>{{ loadingMessage }}</p>
			</div>
		</div>
	</ModalWrapper>
</template>

<script setup>
import { GlobeIcon, LogInIcon, SpinnerIcon, UserIcon, XIcon } from '@modrinth/assets'
import { Button, defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'
import { computed, ref } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { trackEvent } from '@/helpers/analytics'
import { login as login_flow, login_ely_by, login_offline } from '@/helpers/auth'
import { handleSevereError } from '@/store/error.js'

const emit = defineEmits(['login-success', 'login-cancelled'])

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'accounts.login.header',
		defaultMessage: 'Sign in',
	},
	title: {
		id: 'accounts.login.title',
		defaultMessage: 'Choose your login method',
	},
	subtitle: {
		id: 'accounts.login.subtitle',
		defaultMessage: "Select how you'd like to authenticate with Minecraft",
	},
	microsoftTitle: {
		id: 'accounts.login.microsoft.title',
		defaultMessage: 'Microsoft Account',
	},
	microsoftDescription: {
		id: 'accounts.login.microsoft.description',
		defaultMessage: 'Sign in with your Microsoft account to access premium features',
	},
	microsoftFeaturePremiumServers: {
		id: 'accounts.login.microsoft.feature.premium-servers',
		defaultMessage: 'Premium servers (official authentication)',
	},
	microsoftFeatureRealms: {
		id: 'accounts.login.microsoft.feature.realms',
		defaultMessage: 'Minecraft Realms',
	},
	microsoftFeatureSkins: {
		id: 'accounts.login.microsoft.feature.skins',
		defaultMessage: 'Official skins and capes',
	},
	microsoftFeatureCrossPlatform: {
		id: 'accounts.login.microsoft.feature.cross-platform',
		defaultMessage: 'Cross-platform play',
	},
	offlineTitle: {
		id: 'accounts.login.offline.title',
		defaultMessage: 'Offline Mode',
	},
	offlineDescription: {
		id: 'accounts.login.offline.description',
		defaultMessage: 'Play without a Microsoft account using offline authentication',
	},
	offlineFeatureSingleplayer: {
		id: 'accounts.login.offline.feature.singleplayer',
		defaultMessage: 'Single-player worlds',
	},
	offlineFeatureLan: {
		id: 'accounts.login.offline.feature.lan',
		defaultMessage: 'LAN multiplayer',
	},
	offlineFeatureCrackedServers: {
		id: 'accounts.login.offline.feature.cracked-servers',
		defaultMessage: 'Offline/cracked servers',
	},
	offlineFeatureMods: {
		id: 'accounts.login.offline.feature.mods',
		defaultMessage: 'Mod support',
	},
	offlineFeatureNoPremium: {
		id: 'accounts.login.offline.feature.no-premium',
		defaultMessage: 'Cannot access premium servers',
	},
	elybyTitle: {
		id: 'accounts.login.elyby.title',
		defaultMessage: 'Ely.by Account',
	},
	elybyDescription: {
		id: 'accounts.login.elyby.description',
		defaultMessage: 'Sign in with an Ely.by account for skins, capes, and authentication',
	},
	elybyFeatureSkins: {
		id: 'accounts.login.elyby.feature.skins',
		defaultMessage: 'Ely.by skins and capes, in-game and in the launcher',
	},
	elybyFeatureElybyServers: {
		id: 'accounts.login.elyby.feature.elyby-servers',
		defaultMessage: 'Works on ely.by-enabled servers',
	},
	elybyFeatureNoMicrosoft: {
		id: 'accounts.login.elyby.feature.no-microsoft',
		defaultMessage: 'Play Minecraft without a Microsoft account',
	},
	elybyFeatureSomePremium: {
		id: 'accounts.login.elyby.feature.some-premium',
		defaultMessage: 'Some premium servers are unavailable',
	},
	or: {
		id: 'accounts.login.or',
		defaultMessage: 'OR',
	},
	offlineFormTitle: {
		id: 'accounts.login.offline-form.title',
		defaultMessage: 'Create Offline Profile',
	},
	usernameLabel: {
		id: 'accounts.login.username-label',
		defaultMessage: 'Username',
	},
	usernamePlaceholder: {
		id: 'accounts.login.username-placeholder',
		defaultMessage: 'Enter your username',
	},
	createOffline: {
		id: 'accounts.login.create-offline',
		defaultMessage: 'Create Offline Account',
	},
	cancel: {
		id: 'accounts.login.cancel',
		defaultMessage: 'Cancel',
	},
	usernameTooShort: {
		id: 'accounts.login.username.too-short',
		defaultMessage: 'Username must be at least 3 characters long',
	},
	usernameTooLong: {
		id: 'accounts.login.username.too-long',
		defaultMessage: 'Username must be 16 characters or less',
	},
	usernameInvalid: {
		id: 'accounts.login.username.invalid',
		defaultMessage: 'Username can only contain letters, numbers, and underscores',
	},
	elybyFormTitle: {
		id: 'accounts.login.elyby-form.title',
		defaultMessage: 'Sign in with Ely.by',
	},
	elybyUsernameLabel: {
		id: 'accounts.login.elyby.username-label',
		defaultMessage: 'Username or email',
	},
	elybyUsernamePlaceholder: {
		id: 'accounts.login.elyby.username-placeholder',
		defaultMessage: 'Ely.by username or email',
	},
	elybyPasswordLabel: {
		id: 'accounts.login.elyby.password-label',
		defaultMessage: 'Password',
	},
	elybyPasswordPlaceholder: {
		id: 'accounts.login.elyby.password-placeholder',
		defaultMessage: 'Password',
	},
	elybyTokenLabel: {
		id: 'accounts.login.elyby.token-label',
		defaultMessage: 'Two-factor code',
	},
	elybyTokenPlaceholder: {
		id: 'accounts.login.elyby.token-placeholder',
		defaultMessage: 'Code from your authenticator app',
	},
	signIn: {
		id: 'accounts.login.sign-in',
		defaultMessage: 'Sign in',
	},
	elybyTokenError: {
		id: 'accounts.login.elyby.token-error',
		defaultMessage: 'Enter the code from your authenticator app.',
	},
	elybyError: {
		id: 'accounts.login.elyby.error',
		defaultMessage: 'Could not sign in with Ely.by. Check your username and password.',
	},
	openingMicrosoft: {
		id: 'accounts.login.opening-microsoft',
		defaultMessage: 'Opening Microsoft login...',
	},
	creatingOffline: {
		id: 'accounts.login.creating-offline',
		defaultMessage: 'Creating offline account...',
	},
	signingInElyby: {
		id: 'accounts.login.signing-in-elyby',
		defaultMessage: 'Signing in to Ely.by...',
	},
})

const loginModal = ref(null)
const showOfflineForm = ref(false)
const { handleError } = injectNotificationManager()
const offlineUsername = ref('')
const usernameError = ref('')
const isLoading = ref(false)
const loadingMessage = ref('')

const showElyByForm = ref(false)
const elyByUsername = ref('')
const elyByPassword = ref('')
const elyByToken = ref('')
const showElyByToken = ref(false)
const elyByError = ref('')

const elyByCanSubmit = computed(
	() => elyByUsername.value.trim().length > 0 && elyByPassword.value.length > 0 && !isLoading.value,
)

const isUsernameValid = computed(() => {
	return (
		offlineUsername.value.length >= 3 &&
		offlineUsername.value.length <= 16 &&
		/^\w+$/.test(offlineUsername.value) &&
		!usernameError.value
	)
})

function show() {
	loginModal.value?.show()
	showOfflineForm.value = false
	offlineUsername.value = ''
	usernameError.value = ''
	isLoading.value = false
	showElyByForm.value = false
	elyByUsername.value = ''
	elyByPassword.value = ''
	elyByToken.value = ''
	showElyByToken.value = false
	elyByError.value = ''
}

function hide(cancelled = true) {
	loginModal.value?.hide()
	if (cancelled) {
		emit('login-cancelled')
	}
}

async function loginMicrosoft() {
	try {
		// Close offline form if it's open
		showOfflineForm.value = false
		isLoading.value = true
		loadingMessage.value = formatMessage(messages.openingMicrosoft)

		trackEvent('LoginAttempt', { method: 'microsoft' })

		const loggedIn = await login_flow().catch(handleSevereError)

		if (loggedIn) {
			trackEvent('LoginSuccess', { method: 'microsoft' })
			emit('login-success', loggedIn)
			hide(false)
		} else {
			trackEvent('LoginCancelled', { method: 'microsoft' })
		}
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error)
		trackEvent('LoginError', { method: 'microsoft', error: message })
		handleError(error instanceof Error ? error : new Error(message))
	} finally {
		isLoading.value = false
	}
}

function loginOffline() {
	showElyByForm.value = false
	showOfflineForm.value = true
}

function validateUsername() {
	const username = offlineUsername.value

	if (username.length < 3) {
		usernameError.value = formatMessage(messages.usernameTooShort)
	} else if (username.length > 16) {
		usernameError.value = formatMessage(messages.usernameTooLong)
	} else if (!/^\w+$/.test(username)) {
		usernameError.value = formatMessage(messages.usernameInvalid)
	} else {
		usernameError.value = ''
	}
}

async function createOfflineAccount() {
	try {
		isLoading.value = true
		loadingMessage.value = formatMessage(messages.creatingOffline)

		trackEvent('LoginAttempt', { method: 'offline' })

		const offlineAccount = await login_offline(offlineUsername.value)

		trackEvent('LoginSuccess', { method: 'offline' })
		emit('login-success', offlineAccount)
		hide(false)
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error)
		trackEvent('LoginError', { method: 'offline', error: message })
		handleError(error instanceof Error ? error : new Error(message))
	} finally {
		isLoading.value = false
	}
}

function loginElyBy() {
	showOfflineForm.value = false
	showElyByForm.value = true
}

async function submitElyBy() {
	if (!elyByCanSubmit.value) return

	isLoading.value = true
	loadingMessage.value = formatMessage(messages.signingInElyby)
	elyByError.value = ''

	try {
		const password =
			showElyByToken.value && elyByToken.value
				? `${elyByPassword.value}:${elyByToken.value}`
				: elyByPassword.value

		trackEvent('LoginAttempt', { method: 'elyby' })

		const account = await login_ely_by(elyByUsername.value.trim(), password)

		trackEvent('LoginSuccess', { method: 'elyby' })
		emit('login-success', account)
		hide(false)
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error)

		// Ely.by asks for a one-time code when two-factor auth is enabled.
		if (
			message.toLowerCase().includes('two factor') ||
			message.toLowerCase().includes('two-factor')
		) {
			showElyByToken.value = true
			elyByError.value = formatMessage(messages.elybyTokenError)
		} else {
			console.error('Ely.by login failed:', message)
			elyByError.value = formatMessage(messages.elybyError)
		}

		trackEvent('LoginError', { method: 'elyby' })
	} finally {
		isLoading.value = false
	}
}

// Expose show/hide for parent usage
defineExpose({
	show,
	hide,
})
</script>

<style scoped lang="scss">
.login-modal-body {
	display: flex;
	flex-direction: column;
	gap: 1rem;
	max-width: 500px;
	max-height: min(72vh, 660px);
	overflow-y: auto;
	padding: 0.5rem;
}

.login-header {
	text-align: center;

	h2 {
		margin: 0 0 0.5rem 0;
		color: var(--color-contrast);
		font-size: 1.5rem;
	}

	p {
		margin: 0;
		color: var(--color-secondary);
	}
}

.login-options {
	display: flex;
	flex-direction: column;
	gap: 0.75rem;
}

.login-option {
	display: flex;
	gap: 1rem;
	padding: 1rem;
	border: 2px solid var(--color-button-bg);
	border-radius: var(--radius-lg);
	cursor: pointer;
	transition: all 0.2s ease;
	background: var(--color-raised-bg);

	&:hover {
		border-color: var(--color-brand);
		background: var(--color-brand-highlight);
		transform: translateY(-2px);
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.1);
	}

	&.microsoft {
		&:hover {
			border-color: #0078d4;
		}
	}

	&.offline {
		&:hover {
			border-color: var(--color-orange);
		}
	}

	&.elyby {
		&:hover {
			border-color: #7e57c2;
		}
	}
}

.option-icon {
	display: flex;
	align-items: center;
	justify-content: center;
	width: 40px;
	height: 40px;
	border-radius: var(--radius-md);
	background: var(--color-brand);
	color: white;
	flex-shrink: 0;

	.microsoft & {
		background: #0078d4;
	}

	.offline & {
		background: var(--color-orange);
	}

	.elyby & {
		background: #7e57c2;
	}
}

.option-content {
	flex: 1;

	h3 {
		margin: 0 0 0.25rem 0;
		color: var(--color-contrast);
		font-size: 1.1rem;
	}

	p {
		margin: 0 0 0.5rem 0;
		color: var(--color-secondary);
		font-size: 0.85rem;
	}
}

.features-list {
	list-style: none;
	padding: 0;
	margin: 0;

	li {
		font-size: 0.8rem;
		color: var(--color-base);
		padding: 0.05rem 0;
	}

	li[data-warning='true'] {
		color: var(--color-orange);
	}
}

.divider {
	display: flex;
	align-items: center;
	text-align: center;
	margin: 0.25rem 0;

	&::before,
	&::after {
		content: '';
		flex: 1;
		height: 1px;
		background: var(--color-button-bg);
	}

	span {
		padding: 0 1rem;
		color: var(--color-secondary);
		font-size: 0.9rem;
		font-weight: 500;
	}
}

.offline-form {
	background: var(--color-bg);
	border-radius: var(--radius-lg);
	padding: 1.5rem;
	border: 1px solid var(--color-button-bg);

	h3 {
		margin: 0 0 1rem 0;
		color: var(--color-contrast);
	}
}

.input-group {
	margin-bottom: 1rem;

	label {
		display: block;
		margin-bottom: 0.5rem;
		color: var(--color-contrast);
		font-weight: 500;
	}

	input {
		width: 100%;
		padding: 0.75rem;
		border: 1px solid var(--color-button-bg);
		border-radius: var(--radius-md);
		background: var(--color-raised-bg);
		color: var(--color-contrast);
		font-size: 1rem;

		&:focus {
			outline: none;
			border-color: var(--color-brand);
			box-shadow: 0 0 0 2px var(--color-brand-highlight);
		}

		&:invalid {
			border-color: var(--color-red);
		}
	}

	.error {
		display: block;
		margin-top: 0.25rem;
		color: var(--color-red);
		font-size: 0.85rem;
	}
}

.form-actions {
	display: flex;
	gap: 0.75rem;
	justify-content: flex-end;
}

.loading-state {
	display: flex;
	flex-direction: column;
	align-items: center;
	gap: 1rem;
	padding: 2rem;
	text-align: center;

	p {
		margin: 0;
		color: var(--color-secondary);
	}
}
</style>
