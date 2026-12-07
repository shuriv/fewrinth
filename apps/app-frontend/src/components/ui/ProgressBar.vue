<template>
	<div class="progress-bar">
		<div
			class="progress-bar__fill"
			:style="{
				width: `${progress}%`,
				background: error ? 'var(--color-red)' : 'var(--loading-bar-gradient, var(--color-brand))',
			}"
		></div>
	</div>
</template>

<script setup>
defineProps({
	progress: {
		type: Number,
		required: true,
		validator(value) {
			return value >= 0 && value <= 100
		},
	},
	error: {
		type: Boolean,
		default: false,
	},
})
</script>

<style scoped>
.progress-bar {
	width: 100%;
	height: 0.375rem;
	background-color: var(--color-button-bg);
	border-radius: var(--radius-max);
	overflow: hidden;
}

.progress-bar__fill {
	height: 100%;
	border-radius: var(--radius-max);
	transition: width 0.3s ease-out;
}
</style>
