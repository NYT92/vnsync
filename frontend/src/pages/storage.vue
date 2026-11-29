<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { ask } from '@tauri-apps/plugin-dialog'
import {
  VnSyncApi,
  formatBytes,
  type GameStorageUsage,
  type RemoteGameHead
} from '@/services/vnsyncApi'

const toast = useToast()

const usage = ref<GameStorageUsage[]>([])
// gameId -> cloud history, or an error message when the cloud could not be read
const cloud = ref<Record<string, RemoteGameHead[] | string>>({})
const keep = ref(20)
const busyId = ref<string | null>(null)

const totalLocal = computed(() => usage.value.reduce((n, u) => n + u.localBytes, 0))
const totalSnapshots = computed(() => usage.value.reduce((n, u) => n + u.snapshotCount, 0))
const sortedUsage = computed(() => [...usage.value].sort((a, b) => b.localBytes - a.localBytes))
const maxLocal = computed(() => Math.max(1, ...usage.value.map(u => u.localBytes)))

const cloudHeads = (gameId: string) => {
  const c = cloud.value[gameId]
  return Array.isArray(c) ? c : []
}
const cloudBytes = (gameId: string) => cloudHeads(gameId).reduce((n, h) => n + h.totalBytes, 0)
const totalCloud = computed(() => usage.value.reduce((n, u) => n + cloudBytes(u.gameId), 0))

const cloudSummary = (gameId: string) => {
  const c = cloud.value[gameId]
  if (c === undefined) return 'Loading…'
  if (typeof c === 'string') return 'Unavailable'
  if (c.length === 0) return 'None'
  return `${c.length} saves · ${formatBytes(cloudBytes(gameId))}`
}

const gameMenu = (u: GameStorageUsage) => [
  [
    {
      label: 'Open Game',
      icon: 'i-heroicons-arrow-top-right-on-square',
      to: `/game/${u.gameId}`
    }
  ],
  [
    {
      label: 'Delete Cloud Saves',
      icon: 'i-heroicons-cloud',
      color: 'error' as const,
      disabled: cloudHeads(u.gameId).length === 0,
      onSelect: () => handleDeleteCloud(u)
    }
  ]
]

const loadCloud = async () => {
  cloud.value = {}
  await Promise.all(
    usage.value.map(async u => {
      try {
        cloud.value[u.gameId] = await VnSyncApi.listCloudSnapshots(u.gameId)
      } catch (err) {
        cloud.value[u.gameId] = String(err)
      }
    })
  )
}

const load = async () => {
  usage.value = await VnSyncApi.getStorageUsage()
  loadCloud()
}

onMounted(async () => {
  try {
    keep.value = (await VnSyncApi.getAppSettings()).maxLocalSnapshots || 20
  } catch {
    // keep default
  }
  await load()
})

const showError = (title: string, err: unknown) =>
  toast.add({ title, description: String(err), color: 'error', icon: 'i-heroicons-exclamation-circle' })

const handlePrune = async (game: GameStorageUsage | null) => {
  const target = game ? game.title : 'every game'
  const ok = await ask(
    `Delete local snapshots of ${target} except the newest ${keep.value}, pinned ones and the current HEAD? Cloud saves are not affected.`,
    { title: 'Clean Up Local Snapshots', kind: 'warning' }
  )
  if (!ok) return
  busyId.value = game?.gameId ?? '*'
  try {
    const out = await VnSyncApi.pruneLocalSnapshots(game?.gameId ?? null, keep.value)
    toast.add({
      title: 'Local Snapshots Cleaned',
      description: `Deleted ${out.deleted} snapshots, freed ${formatBytes(out.freedBytes)}.`,
      color: 'success',
      icon: 'i-heroicons-trash'
    })
    await load()
  } catch (err) {
    showError('Clean Up Failed', err)
  } finally {
    busyId.value = null
  }
}

const handleDeleteCloud = async (game: GameStorageUsage) => {
  const ok = await ask(
    `Permanently delete all cloud saves of ${game.title}? Other PCs can no longer download them. Saves on this PC are not affected.`,
    { title: 'Delete Cloud Saves', kind: 'warning' }
  )
  if (!ok) return
  busyId.value = game.gameId
  try {
    await VnSyncApi.deleteCloudGameData(game.gameId)
    toast.add({
      title: 'Cloud Saves Deleted',
      description: game.title,
      color: 'neutral',
      icon: 'i-heroicons-cloud'
    })
    await load()
  } catch (err) {
    showError('Delete Failed', err)
  } finally {
    busyId.value = null
  }
}
</script>


<template>
  <UDashboardPanel id="storage-panel">
    <template #header>
      <UDashboardNavbar title="Save Storage">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            label="Refresh"
            icon="i-heroicons-arrow-path"
            color="neutral"
            variant="subtle"
            @click="load"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="max-w-4xl w-full min-w-0 mx-auto space-y-6">
        <!-- Totals -->
        <div class="grid grid-cols-[repeat(auto-fit,minmax(10rem,1fr))] gap-3">
          <div class="rounded-lg ring-1 ring-default bg-elevated/40 p-4 min-w-0">
            <p class="text-xs text-muted">This PC</p>
            <p class="text-xl font-semibold text-highlighted truncate">{{ formatBytes(totalLocal) }}</p>
            <p class="text-xs text-muted truncate">{{ totalSnapshots }} snapshots</p>
          </div>
          <div class="rounded-lg ring-1 ring-default bg-elevated/40 p-4 min-w-0">
            <p class="text-xs text-muted">Cloud</p>
            <p class="text-xl font-semibold text-highlighted truncate">{{ formatBytes(totalCloud) }}</p>
            <p class="text-xs text-muted truncate">across {{ usage.length }} games</p>
          </div>
        </div>

        <!-- Clean up -->
        <UCard variant="outline">
          <div class="flex flex-wrap items-end justify-between gap-4">
            <div class="min-w-0 flex-1 basis-64">
              <h2 class="text-sm font-semibold text-highlighted">Clean up local snapshots</h2>
              <p class="text-xs text-muted">
                Keeps the newest snapshots, pinned ones, and the current HEAD of each game. Cloud saves are not touched.
              </p>
            </div>
            <div class="flex flex-wrap items-end gap-2">
              <UFormField label="Keep newest">
                <UInputNumber v-model="keep" :min="1" :max="500" class="w-28" />
              </UFormField>
              <UButton
                label="Clean Up All"
                icon="i-heroicons-trash"
                color="warning"
                variant="subtle"
                :loading="busyId === '*'"
                @click="handlePrune(null)"
              />
            </div>
          </div>
        </UCard>

        <!-- Per game -->
        <UCard variant="outline" :ui="{ body: 'p-0 sm:p-0' }">
          <UEmpty
            v-if="usage.length === 0"
            icon="i-heroicons-archive-box"
            title="No Games Yet"
            description="Add a game to start tracking its saves."
            class="p-6"
          />
          <ul v-else class="divide-y divide-default">
            <li
              v-for="u in sortedUsage"
              :key="u.gameId"
              class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-3 px-4 py-3"
            >
              <div class="min-w-0 space-y-1.5">
                <RouterLink
                  :to="`/game/${u.gameId}`"
                  class="block text-sm font-semibold text-highlighted hover:text-primary truncate"
                  :title="u.title"
                >
                  {{ u.title }}
                </RouterLink>

                <div class="h-1.5 rounded-full bg-elevated overflow-hidden" aria-hidden="true">
                  <div
                    class="h-full rounded-full bg-primary"
                    :style="{ width: `${(u.localBytes / maxLocal) * 100}%` }"
                  />
                </div>

                <div class="flex flex-wrap gap-x-4 gap-y-0.5 text-xs text-muted">
                  <span class="inline-flex items-center gap-1 min-w-0">
                    <UIcon name="i-heroicons-computer-desktop" class="size-3.5 shrink-0" />
                    <span class="truncate">
                      {{ u.snapshotCount }} snapshots · {{ formatBytes(u.localBytes) }}<template v-if="u.pinnedCount">
                        · {{ u.pinnedCount }} pinned</template>
                    </span>
                  </span>
                  <span
                    class="inline-flex items-center gap-1 min-w-0"
                    :class="{ 'text-error': typeof cloud[u.gameId] === 'string' }"
                    :title="typeof cloud[u.gameId] === 'string' ? (cloud[u.gameId] as string) : undefined"
                  >
                    <UIcon name="i-heroicons-cloud" class="size-3.5 shrink-0" />
                    <span class="truncate">{{ cloudSummary(u.gameId) }}</span>
                  </span>
                </div>
              </div>

              <div class="flex items-center gap-1">
                <UButton
                  label="Clean Up"
                  icon="i-heroicons-trash"
                  color="neutral"
                  variant="subtle"
                  size="sm"
                  class="hidden sm:inline-flex"
                  :loading="busyId === u.gameId"
                  :disabled="u.snapshotCount <= keep"
                  @click="handlePrune(u)"
                />
                <UButton
                  icon="i-heroicons-trash"
                  color="neutral"
                  variant="subtle"
                  size="sm"
                  class="sm:hidden"
                  aria-label="Clean up local snapshots"
                  :loading="busyId === u.gameId"
                  :disabled="u.snapshotCount <= keep"
                  @click="handlePrune(u)"
                />
                <UDropdownMenu :items="gameMenu(u)">
                  <UButton
                    icon="i-heroicons-ellipsis-vertical"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="`More actions for ${u.title}`"
                  />
                </UDropdownMenu>
              </div>
            </li>
          </ul>
        </UCard>
      </div>
    </template>
  </UDashboardPanel>
</template>
