import type { SkinEarsData } from '@modrinth/ui'
import { invoke } from '@tauri-apps/api/core'

import type { Skin } from '@/helpers/skins'

/** Returns the asset URL of the skin's full-body preview, rendering it if it is not cached. */
export function renderSkinPreview(skin: Skin, capeTexture?: string): Promise<string> {
	return invoke('plugin:minecraft-skins|render_skin_preview', { skin, capeTexture })
}

/** Returns the asset URL of the skin's head image, rendering it if it is not cached. */
export function renderSkinHead(skin: Skin): Promise<string> {
	return invoke('plugin:minecraft-skins|render_skin_head', { skin })
}

/** Resolves to `null` if the texture has no Ears data. */
export function getSkinEars(texture: string, slim: boolean): Promise<SkinEarsData | null> {
	return invoke('plugin:minecraft-skins|get_skin_ears', { texture, slim })
}

/** Exports the equipped offline skin as a local resource pack into an instance. */
export function applyOfflineSkinResourcepack(instanceId: string): Promise<string> {
	return invoke('plugin:minecraft-skins|apply_offline_skin_resourcepack', { instanceId })
}

/** Opens the built-in Ely.by skin manager window and refreshes the skin on close. */
export function openElyBySkinManager(): Promise<void> {
	return invoke('plugin:minecraft-skins|open_ely_by_skin_manager')
}

/** Forces a fresh fetch of the active Ely.by skin and cape textures from Ely.by. */
export function refreshElyBySkin(): Promise<void> {
	return invoke('plugin:minecraft-skins|refresh_ely_by_skin')
}
