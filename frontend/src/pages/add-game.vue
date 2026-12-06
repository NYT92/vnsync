<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { open } from '@tauri-apps/plugin-dialog'
import {
  VnSyncApi,
  buildLocaleSelectItems,
  type VndbResult,
  type Game,
  type SaveLocationEntry,
  type LocaleEmulatorStatus
} from '@/services/vnsyncApi'

const router = useRouter()
const toast = useToast()

const vndbQuery = ref('')
const vndbResults = ref<VndbResult[]>([])
const isSearchingVndb = ref(false)

const form = ref<Game>({
  id: '',
  title: '',
  originalTitle: '',
  vndbId: '',
  engine: 'Custom / Generic',
  developer: '',
  publisher: '',
  releaseDate: '',
  genre: 'Visual Novel',
  rating: '',
  description: '',
  status: 'Not Started',
  progress: 0,
  thumbnail: '',
  exePath: '',
  protonPrefix: '',
  launchLocale: '',
  savePaths: ['<game_dir>/save'],
  playtimeSeconds: 0,
  lastPlayedAt: null,
  headSnapshotId: null,
  syncStatus: 'Local Only'
})

const resolvedPreview = ref<string[]>([])
const detectedFileCount = ref<number>(0)
const newSavePath = ref('')
const isSubmitting = ref(false)
const savePresets = ref<SaveLocationEntry[]>([])
const saveDbSource = ref<'default' | 'custom'>('default')
const selectedPresetId = ref<string>('')
const localeStatus = ref<LocaleEmulatorStatus | null>(null)

const localeSelectItems = computed(() =>
  buildLocaleSelectItems(localeStatus.value?.profiles)
)

const selectedLocale = computed({
  get: () => form.value.launchLocale?.trim() || 'system',
  set: (val: string) => {
    form.value.launchLocale = val === 'system' ? '' : val
  }
})

const engines = [
  'Ren\'Py',
  'TyranoBuilder',
  'Nitroplus / NPK',
  'Nitroplus / NPA',
  'RPG Maker MV',
  'RPG Maker MZ',
  'RPG Maker VX / XP',
  'Kirikiri / KAG',
  'Unity',
  'BGI / Ethornell',
  'SiglusEngine',
  'MAGES. Engine',
  'Custom / Generic'
]

const statuses = ['Not Started', 'Playing', 'Completed', 'On Hold', 'Dropped']

const presetSelectItems = computed(() =>
  savePresets.value.map(p => ({
    label: p.developer ? `${p.title} (${p.developer})` : p.title,
    value: p.id
  }))
)

const loadPresetDatabase = async () => {
  try {
    const status = await VnSyncApi.getSaveLocationDb()
    savePresets.value = status.entries
    saveDbSource.value = status.source
  } catch (err) {
    console.error('Failed loading save location DB:', err)
  }
}

onMounted(async () => {
  await loadPresetDatabase()
  localeStatus.value = await VnSyncApi.getLocaleEmulatorStatus().catch(() => null)
})

const applySavePreset = async (presetId: string) => {
  const preset = savePresets.value.find(p => p.id === presetId)
  if (!preset) return
  if (preset.engine) form.value.engine = preset.engine
  if (!form.value.title && !preset.title.includes('Template')) {
    form.value.title = preset.title
  }
  if (!form.value.developer && preset.developer && preset.developer !== 'Generic') {
    form.value.developer = preset.developer
  }
  const titleToken = form.value.title.trim() || preset.title
  form.value.savePaths = preset.savePaths.map(p => p.replace('<game_title>', titleToken))
  await refreshPreview()
  toast.add({
    title: 'Save Location Applied',
    description: preset.notes || `Loaded ${preset.savePaths.length} save path rules for ${preset.title}.`,
    color: 'primary',
    icon: 'i-heroicons-folder-open'
  })
}

const handleLoadCustomJson = async () => {
  try {
    const selected = await open({
      multiple: false,
      title: 'Select Custom Save Locations JSON',
      filters: [{ name: 'JSON Database', extensions: ['json'] }]
    })
    if (typeof selected === 'string' && selected) {
      const status = await VnSyncApi.loadCustomSaveLocations(selected)
      savePresets.value = status.entries
      saveDbSource.value = status.source
      toast.add({
        title: 'Custom Save Database Loaded',
        description: `Loaded ${status.entries.length} save location presets from custom JSON.`,
        color: 'success',
        icon: 'i-heroicons-check-circle'
      })
    }
  } catch (err: any) {
    toast.add({
      title: 'Invalid Save Locations JSON',
      description: String(err),
      color: 'error',
      icon: 'i-heroicons-exclamation-circle'
    })
  }
}

const handleResetDefaultJson = async () => {
  try {
    const status = await VnSyncApi.resetSaveLocations()
    savePresets.value = status.entries
    saveDbSource.value = status.source
    selectedPresetId.value = ''
    toast.add({
      title: 'Restored Default Save Database',
      description: `Using built-in database (${status.entries.length} presets).`,
      color: 'neutral',
      icon: 'i-heroicons-arrow-path'
    })
  } catch (err: any) {
    console.error('Reset save locations failed:', err)
  }
}

const saveDbMenu = computed(() => [
  [
    {
      label: saveDbSource.value === 'custom'
        ? `Custom database (${savePresets.value.length} presets)`
        : `Default database (${savePresets.value.length} presets)`,
      type: 'label' as const
    },
    {
      label: 'Load Custom JSON',
      icon: 'i-heroicons-arrow-up-tray',
      onSelect: handleLoadCustomJson
    },
    ...(saveDbSource.value === 'custom'
      ? [{ label: 'Use Default Database', icon: 'i-heroicons-arrow-path', onSelect: handleResetDefaultJson }]
      : [])
  ]
])

const refreshPreview = async () => {
  resolvedPreview.value = await VnSyncApi.previewResolvedPaths(
    form.value.savePaths,
    form.value.exePath,
    form.value.protonPrefix
  )
}

const handleSearchVndb = async () => {
  if (!vndbQuery.value.trim()) return
  isSearchingVndb.value = true
  try {
    vndbResults.value = await VnSyncApi.searchVndb(vndbQuery.value)
    if (vndbResults.value.length === 0) {
      toast.add({
        title: 'No VNDB results',
        description: `No visual novels matched "${vndbQuery.value}".`,
        color: 'neutral',
        icon: 'i-heroicons-magnifying-glass'
      })
    }
  } catch (err: any) {
    toast.add({
      title: 'VNDB Search Error',
      description: String(err),
      color: 'error',
      icon: 'i-heroicons-exclamation-circle'
    })
  } finally {
    isSearchingVndb.value = false
  }
}

const applyVndbEntry = async (entry: VndbResult) => {
  form.value.title = entry.title
  form.value.originalTitle = entry.alttitle
  form.value.vndbId = entry.id
  form.value.developer = entry.developer
  form.value.releaseDate = entry.released
  form.value.description = entry.description
  if (entry.imageUrl) {
    form.value.thumbnail = entry.imageUrl
  }
  vndbResults.value = []

  // Auto-match against Save Location Database by VNDB ID, title, or Nitroplus/Nitro+CHiRAL studio
  const matchedPreset =
    savePresets.value.find(p => p.vndbId && p.vndbId === entry.id) ||
    savePresets.value.find(p => p.title.toLowerCase() === entry.title.toLowerCase()) ||
    (entry.developer?.toLowerCase().includes('chiral')
      ? savePresets.value.find(p => p.id === 'nitro-chiral-generic')
      : entry.developer?.toLowerCase().includes('nitro')
        ? savePresets.value.find(p => p.id === 'nitroplus-generic')
        : undefined)

  if (matchedPreset) {
    selectedPresetId.value = matchedPreset.id
    await applySavePreset(matchedPreset.id)
  }

  toast.add({
    title: 'Metadata Applied',
    description: `Populated metadata from ${entry.title} (${entry.id})`,
    color: 'success',
    icon: 'i-heroicons-sparkles'
  })
}

const browseExecutable = async () => {
  try {
    const selected = await open({
      multiple: false,
      title: 'Select Game Executable'
    })
    if (typeof selected === 'string' && selected) {
      form.value.exePath = selected
      await runEngineAutoDetect()
    }
  } catch (err) {
    console.error('File dialog error:', err)
  }
}

const runEngineAutoDetect = async () => {
  if (!form.value.exePath.trim()) return
  try {
    const det = await VnSyncApi.detectGameEngine(
      form.value.exePath,
      form.value.protonPrefix
    )
    form.value.engine = det.engine
    if (!form.value.title) {
      form.value.title = det.suggestedTitle
    }
    form.value.savePaths = det.canonicalSavePaths
    resolvedPreview.value = det.resolvedSavePaths
    detectedFileCount.value = det.existingSaveFiles
    toast.add({
      title: `Detected ${det.engine}`,
      description: `Found ${det.existingSaveFiles} existing save files in resolved path.`,
      color: 'primary',
      icon: 'i-heroicons-cpu-chip'
    })
  } catch (err) {
    console.error('Auto-detect failed:', err)
  }
}

const browseSaveFolder = async () => {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: 'Select Save Data Directory'
    })
    if (typeof selected === 'string' && selected) {
      form.value.savePaths.push(selected)
      await refreshPreview()
    }
  } catch (err) {
    console.error('Folder dialog error:', err)
  }
}

const browseSaveFile = async () => {
  try {
    const selected = await open({
      directory: false,
      multiple: true,
      title: 'Select Save File(s)'
    })
    if (Array.isArray(selected)) {
      form.value.savePaths.push(...selected)
      await refreshPreview()
    } else if (typeof selected === 'string' && selected) {
      form.value.savePaths.push(selected)
      await refreshPreview()
    }
  } catch (err) {
    console.error('File dialog error:', err)
  }
}

const addCustomSavePattern = async () => {
  if (!newSavePath.value.trim()) return
  form.value.savePaths.push(newSavePath.value.trim())
  newSavePath.value = ''
  await refreshPreview()
}

const removeSavePath = async (idx: number) => {
  form.value.savePaths.splice(idx, 1)
  await refreshPreview()
}

const handleSubmit = async () => {
  if (!form.value.title.trim()) return
  isSubmitting.value = true
  try {
    const saved = await VnSyncApi.saveGame(form.value)
    toast.add({
      title: 'Game Added',
      description: `${saved.title} added to your library.`,
      color: 'success',
      icon: 'i-heroicons-check-circle'
    })
    router.push(`/game/${saved.id}`)
  } catch (err) {
    toast.add({
      title: 'Failed to save game',
      description: String(err),
      color: 'error',
      icon: 'i-heroicons-exclamation-circle'
    })
  } finally {
    isSubmitting.value = false
  }
}
</script>


<template>
  <UDashboardPanel id="add-game-panel">
    <template #header>
      <UDashboardNavbar title="Add Game">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>

        <template #right>
          <UButton label="Cancel" color="neutral" variant="ghost" to="/" />
          <UButton
            label="Save to Library"
            icon="i-heroicons-check"
            color="primary"
            :loading="isSubmitting"
            :disabled="!form.title.trim()"
            @click="handleSubmit"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="max-w-3xl w-full mx-auto space-y-6">
        <!-- 1. Find the game on VNDB -->
        <UCard variant="outline">
          <template #header>
            <div class="flex items-center gap-2">
              <UIcon name="i-heroicons-sparkles" class="size-5 text-primary" />
              <h2 class="text-sm font-semibold text-highlighted">Auto-fill from VNDB</h2>
            </div>
          </template>

          <div class="space-y-3">
            <UFieldGroup class="w-full">
              <UInput
                v-model="vndbQuery"
                icon="i-heroicons-magnifying-glass"
                placeholder="Search a visual novel title, e.g. Steins;Gate"
                class="flex-1"
                aria-label="Search VNDB"
                @keyup.enter="handleSearchVndb"
              />
              <UButton
                label="Search"
                color="primary"
                variant="subtle"
                :loading="isSearchingVndb"
                @click="handleSearchVndb"
              />
            </UFieldGroup>
            <p class="text-xs text-muted">
              Fills in the title, cover art, developer, release date, and synopsis.
            </p>

            <div
              v-if="vndbResults.length > 0"
              class="grid grid-cols-1 sm:grid-cols-2 gap-2.5 max-h-72 overflow-y-auto p-0.5"
            >
              <button
                v-for="item in vndbResults"
                :key="item.id"
                type="button"
                class="flex gap-3 items-center p-2 text-left rounded-lg bg-elevated/50 ring-1 ring-default hover:ring-2 hover:ring-primary/50 focus-visible:ring-2 focus-visible:ring-primary transition-all outline-none"
                @click="applyVndbEntry(item)"
              >
                <img
                  v-if="item.imageUrl"
                  :src="item.imageUrl"
                  :alt="item.title"
                  class="w-10 h-14 object-cover rounded shrink-0"
                />
                <div class="min-w-0 flex-1">
                  <p class="text-sm font-semibold text-highlighted truncate">{{ item.title }}</p>
                  <p class="text-xs text-muted truncate">
                    {{ item.developer || item.alttitle }}
                    <span v-if="item.released"> · {{ item.released }}</span>
                  </p>
                </div>
              </button>
            </div>
          </div>
        </UCard>

        <!-- 2. Game details -->
        <UCard variant="outline">
          <template #header>
            <div class="flex items-center gap-2">
              <UIcon name="i-heroicons-document-text" class="size-5 text-primary" />
              <h2 class="text-sm font-semibold text-highlighted">Game Details</h2>
              <UBadge
                v-if="form.vndbId"
                :label="form.vndbId"
                color="neutral"
                variant="subtle"
                size="sm"
                class="ml-auto"
              />
            </div>
          </template>

          <div class="flex flex-col sm:flex-row gap-5">
            <div
              class="w-28 aspect-[2/3] shrink-0 rounded-lg overflow-hidden bg-elevated ring-1 ring-default flex items-center justify-center self-center sm:self-start"
            >
              <img
                v-if="form.thumbnail"
                :src="form.thumbnail"
                :alt="form.title || 'Cover'"
                class="w-full h-full object-cover"
              />
              <UIcon v-else name="i-heroicons-photo" class="size-8 text-dimmed" />
            </div>

            <div class="flex-1 min-w-0 grid grid-cols-1 sm:grid-cols-2 gap-4">
              <UFormField label="Title" required class="sm:col-span-2">
                <UInput v-model="form.title" placeholder="Game title" class="w-full" />
              </UFormField>
              <UFormField label="Original Title">
                <UInput v-model="form.originalTitle" placeholder="Japanese / original" class="w-full" />
              </UFormField>
              <UFormField label="Developer">
                <UInput v-model="form.developer" placeholder="e.g. Key, TYPE-MOON" class="w-full" />
              </UFormField>
              <UFormField label="Release Date">
                <UInput v-model="form.releaseDate" type="date" class="w-full" />
              </UFormField>
              <UFormField label="Play Status">
                <USelect v-model="form.status" :items="statuses" class="w-full" />
              </UFormField>
              <UFormField label="Cover Image URL" class="sm:col-span-2">
                <UInput v-model="form.thumbnail" placeholder="https://..." class="w-full" />
              </UFormField>
            </div>
          </div>

          <UFormField label="Synopsis / Notes" class="mt-4">
            <UTextarea v-model="form.description" :rows="3" autoresize class="w-full" />
          </UFormField>
        </UCard>

        <!-- 3. Executable and save locations -->
        <UCard variant="outline">
          <template #header>
            <div class="flex items-center gap-2">
              <UIcon name="i-heroicons-cpu-chip" class="size-5 text-primary" />
              <h2 class="text-sm font-semibold text-highlighted">Game Files &amp; Saves</h2>
              <UBadge
                v-if="form.exePath"
                :label="`${detectedFileCount} save files found`"
                :color="detectedFileCount > 0 ? 'success' : 'neutral'"
                variant="subtle"
                size="sm"
                class="ml-auto"
              />
            </div>
          </template>

          <div class="space-y-5">
            <UFormField
              label="Game Executable"
              description="VNSync detects the engine and save folder from it."
            >
              <UFieldGroup class="w-full">
                <UInput
                  v-model="form.exePath"
                  icon="i-heroicons-command-line"
                  placeholder="C:\Games\MyVN\Game.exe"
                  class="flex-1"
                  @change="runEngineAutoDetect"
                />
                <UButton
                  label="Browse"
                  icon="i-heroicons-folder-open"
                  color="neutral"
                  variant="subtle"
                  @click="browseExecutable"
                />
                <UButton
                  label="Detect"
                  icon="i-heroicons-bolt"
                  color="primary"
                  variant="soft"
                  :disabled="!form.exePath.trim()"
                  @click="runEngineAutoDetect"
                />
              </UFieldGroup>
            </UFormField>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <UFormField label="Engine">
                <USelect v-model="form.engine" :items="engines" class="w-full" />
              </UFormField>
              <UFormField label="Wine / Proton Prefix" hint="Linux only">
                <UInput
                  v-model="form.protonPrefix"
                  placeholder="~/.../compatdata/12345"
                  class="w-full"
                  @change="refreshPreview"
                />
              </UFormField>
            </div>

            <UFormField
              label="Launch Locale"
              description="Simulate Japanese or another locale for this game without changing your OS system locale."
            >
              <USelect
                v-model="selectedLocale"
                :items="localeSelectItems"
                class="w-full"
              />
            </UFormField>

            <USeparator />

            <div class="space-y-3">
              <div>
                <p class="text-sm font-medium text-highlighted">Save Locations</p>
                <p class="text-xs text-muted">Portable rules, resolved on every device.</p>
              </div>

              <div class="flex gap-2">
                <USelect
                  v-model="selectedPresetId"
                  :items="presetSelectItems"
                  placeholder="Apply a preset (game or engine)"
                  class="flex-1 min-w-0"
                  @update:model-value="applySavePreset"
                />
                <UDropdownMenu :items="saveDbMenu">
                  <UButton
                    icon="i-heroicons-ellipsis-vertical"
                    color="neutral"
                    variant="subtle"
                    aria-label="Save location database options"
                  />
                </UDropdownMenu>
              </div>

              <ul v-if="form.savePaths.length" class="divide-y divide-default rounded-lg ring-1 ring-default">
                <li
                  v-for="(pattern, idx) in form.savePaths"
                  :key="idx"
                  class="flex items-center gap-2 pl-3 pr-1 py-1.5"
                >
                  <div class="min-w-0 flex-1">
                    <p class="text-xs font-mono text-highlighted truncate" :title="pattern">{{ pattern }}</p>
                    <p
                      v-if="resolvedPreview[idx] && resolvedPreview[idx] !== pattern"
                      class="text-[11px] font-mono text-muted truncate"
                      :title="resolvedPreview[idx]"
                    >
                      {{ resolvedPreview[idx] }}
                    </p>
                  </div>
                  <UButton
                    icon="i-heroicons-x-mark"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="`Remove ${pattern}`"
                    @click="removeSavePath(idx)"
                  />
                </li>
              </ul>
              <p v-else class="text-xs text-muted">No save locations yet. Add one below.</p>

              <div class="flex flex-col sm:flex-row gap-2">
                <UFieldGroup class="flex-1 min-w-0">
                  <UInput
                    v-model="newSavePath"
                    placeholder="e.g. <game_dir>/savedata"
                    class="flex-1 min-w-0"
                    aria-label="New save location rule"
                    @keyup.enter="addCustomSavePattern"
                  />
                  <UButton
                    label="Add"
                    color="neutral"
                    variant="subtle"
                    :disabled="!newSavePath.trim()"
                    @click="addCustomSavePattern"
                  />
                </UFieldGroup>
                <div class="flex gap-2">
                  <UButton
                    label="File"
                    icon="i-heroicons-document-plus"
                    color="neutral"
                    variant="outline"
                    @click="browseSaveFile"
                  />
                  <UButton
                    label="Folder"
                    icon="i-heroicons-folder-plus"
                    color="neutral"
                    variant="outline"
                    @click="browseSaveFolder"
                  />
                </div>
              </div>
            </div>
          </div>
        </UCard>
      </div>
    </template>
  </UDashboardPanel>
</template>
