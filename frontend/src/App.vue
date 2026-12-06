<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from "vue";
import { useRouter } from "vue-router";
import { useColorMode } from "@vueuse/core";
import { getVersion } from "@tauri-apps/api/app";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { NavigationMenuItem, ContextMenuItem } from "@nuxt/ui";

import TitleBar from "./components/TitleBar.vue";
import AppLogo from "./components/AppLogo.vue";
import LockScreen from "./components/LockScreen.vue";
import { VnSyncApi, type BackgroundSyncReport, type LockStatus } from "./services/vnsyncApi";
import { WindowService } from "./services/windowService";
import {
  applyTheme,
  initThemeFromCache,
  storeValueToThemeMode,
  type ThemeMode,
} from "./services/theme";

const router = useRouter();
const appVersion = ref("Desktop");
const deviceName = ref("Unknown Device");
const activeProvider = ref("Local Vault");

initThemeFromCache();
const colorMode = useColorMode();
let syncingTheme = false;

const persistThemeMode = async (mode: ThemeMode) => {
  try {
    const current = await VnSyncApi.getAppSettings();
    if (current && current.theme !== mode) {
      await VnSyncApi.saveAppSettings({ ...current, theme: mode });
    }
  } catch {
    // fallback in browser preview
  }
};

const setTheme = (mode: ThemeMode) => {
  syncingTheme = true;
  applyTheme({ mode });
  syncingTheme = false;
  void persistThemeMode(mode);
};

watch(colorMode.store, (val) => {
  if (syncingTheme) return;
  const mode = storeValueToThemeMode(val);
  syncingTheme = true;
  applyTheme({ mode });
  syncingTheme = false;
  void persistThemeMode(mode);
});

const globalContextItems = computed<ContextMenuItem[][]>(() => [
  [
    {
      label: "VNSync Quick Actions",
      type: "label",
    },
    {
      label: "Add Game",
      icon: "i-heroicons-plus-circle",
      onSelect: () => router.push("/add-game"),
    },
    {
      label: "Go to Game Library",
      icon: "i-heroicons-rectangle-stack",
      onSelect: () => router.push("/"),
    },
    {
      label: "Cloud & Storage Settings",
      icon: "i-heroicons-cloud-arrow-up",
      onSelect: () => router.push("/settings"),
    },
  ],
  [
    {
      label: "Appearance",
      icon: "i-heroicons-swatch",
      children: [
        {
          label: "Light Theme",
          icon: "i-heroicons-sun",
          onSelect: () => setTheme("light"),
        },
        {
          label: "Dark Theme",
          icon: "i-heroicons-moon",
          onSelect: () => setTheme("dark"),
        },
        {
          label: "System Default",
          icon: "i-heroicons-computer-desktop",
          onSelect: () => setTheme("system"),
        },
      ],
    },
    {
      label: "Reload Interface",
      icon: "i-heroicons-arrow-path",
      onSelect: () => window.location.reload(),
    },
  ],
  [
    {
      label: "Hide to System Tray",
      icon: "i-heroicons-arrow-down-on-square",
      onSelect: () => WindowService.hideToTray(),
    },
    {
      label: "Exit VNSync",
      icon: "i-heroicons-power",
      color: "error",
      onSelect: () => WindowService.quitApp(),
    },
  ],
]);

const loadSidebarStatus = async () => {
  try {
    const settings = await VnSyncApi.getAppSettings();
    if (settings?.deviceName) deviceName.value = settings.deviceName;
    if (settings) {
      syncingTheme = true;
      applyTheme({
        mode: settings.theme as ThemeMode,
        primary: settings.themePrimary,
        neutral: settings.themeNeutral,
      });
      syncingTheme = false;
    }
    const profiles = await VnSyncApi.getStorageProfiles();
    const active = profiles.find((p) => p.isActive);
    if (active)
      activeProvider.value = `${active.name} (${active.providerType.toUpperCase()})`;
  } catch {
    // fallback in browser preview
  }
};

onMounted(loadSidebarStatus);
onMounted(async () => {
  try {
    const version = await getVersion();
    appVersion.value = `v${version}`;
  } catch {
    // not running inside Tauri; keep static version
  }
});

// App lock. The locked flag lives in Rust; this only mirrors it and tracks idle time.
const toast = useToast();
const lockStatus = ref<LockStatus | null>(null);
const locked = computed(() => lockStatus.value?.locked ?? false);
let lastActivity = Date.now();
let idleTimer: ReturnType<typeof setInterval> | undefined;
const unlisteners: UnlistenFn[] = [];

const refreshLockStatus = async () => {
  try {
    lockStatus.value = await VnSyncApi.getLockStatus();
  } catch {
    // not running inside Tauri
  }
};

const idleExpired = () => {
  const s = lockStatus.value;
  return (
    !!s?.enabled &&
    !s.locked &&
    s.idleMinutes > 0 &&
    Date.now() - lastActivity > s.idleMinutes * 60_000
  );
};

const checkIdle = async () => {
  if (idleExpired()) await VnSyncApi.lockApp().catch(() => {});
};

// Checked before recording activity, so coming back after a long break locks first.
const onActivity = () => {
  if (idleExpired()) void checkIdle();
  else lastActivity = Date.now();
};
const activityEvents = ["mousemove", "mousedown", "keydown", "wheel", "touchstart"];

onMounted(async () => {
  await refreshLockStatus();
  activityEvents.forEach((e) => window.addEventListener(e, onActivity, { passive: true }));
  idleTimer = setInterval(async () => {
    await refreshLockStatus();
    await checkIdle();
  }, 15_000);
  try {
    unlisteners.push(
      await listen<boolean>("lock:changed", async () => {
        lastActivity = Date.now();
        await refreshLockStatus();
      }),
      await listen<BackgroundSyncReport>("sync:background", ({ payload }) => {
        if (payload.conflicts.length)
          toast.add({
            title: "Save conflict",
            description: `Choose which saves to keep: ${payload.conflicts.join(", ")}`,
            color: "warning",
            icon: "i-heroicons-exclamation-triangle",
          });
        if (payload.errors.length)
          toast.add({
            title: "Background sync failed",
            description: payload.errors.join("; "),
            color: "error",
            icon: "i-heroicons-exclamation-circle",
          });
      }),
    );
  } catch {
    // not running inside Tauri
  }
});

onUnmounted(() => {
  activityEvents.forEach((e) => window.removeEventListener(e, onActivity));
  clearInterval(idleTimer);
  unlisteners.forEach((u) => u());
});

// Taller, roomier sidebar links when expanded; centered square icons when collapsed.
const navUi = (collapsed: boolean) => ({
  list: "space-y-1",
  link: collapsed
    ? "justify-center px-1.5 py-1.5"
    : "px-3 py-2.5 gap-3 text-[15px]",
  linkLeadingIcon: "size-5",
});

const navItems: NavigationMenuItem[][] = [
  [
    {
      label: "Library",
      icon: "i-heroicons-rectangle-stack",
      to: "/",
    },
    {
      label: "Add Game",
      icon: "i-heroicons-plus-circle",
      to: "/add-game",
    },
    {
      label: "Save Storage",
      icon: "i-heroicons-circle-stack",
      to: "/storage",
    },
    {
      label: "Cloud & Settings",
      icon: "i-heroicons-cog-6-tooth",
      to: "/settings",
    },
  ],
  [
    {
      label: "About VNSync",
      icon: "i-heroicons-information-circle",
      to: "/about",
    },
  ],
];
</script>

<template>
  <UApp>
    <UContextMenu :items="globalContextItems" :ui="{ content: 'w-56' }">
      <div class="h-screen w-screen overflow-hidden" @contextmenu.prevent>
        <TitleBar />
        <UDashboardGroup
          :ui="{ base: 'fixed top-8 inset-x-0 bottom-0 flex overflow-hidden' }"
          :inert="locked"
        >
          <UDashboardSidebar
            collapsible
            resizable
            :min-size="16"
            :default-size="20"
            :max-size="28"
            :ui="{ root: 'min-h-0 h-full' }"
            class="bg-elevated/40"
          >
            <template #header="{ collapsed }">
              <div
                class="flex items-center gap-2.5 py-1"
                :class="collapsed ? 'justify-center w-full' : 'px-1'"
              >
                <div
                  class="size-7 rounded-full bg-primary/15 text-primary flex items-center justify-center shrink-0"
                >
                  <AppLogo class="size-4.5" />
                </div>
                <div v-if="!collapsed" class="min-w-0">
                  <p class="text-sm font-bold text-highlighted leading-none">
                    VNSync
                  </p>
                  <p class="text-[11px] text-muted truncate mt-0.5 shrink-0">
                    {{ appVersion }}
                  </p>
                </div>
              </div>
            </template>

            <template #default="{ collapsed }">
              <UNavigationMenu
                :collapsed="collapsed"
                :items="navItems[0]"
                orientation="vertical"
                :ui="navUi(collapsed)"
              />

              <UNavigationMenu
                :collapsed="collapsed"
                :items="navItems[1]"
                orientation="vertical"
                :ui="navUi(collapsed)"
                class="mt-auto"
              />
            </template>

            <template #footer="{ collapsed }">
              <div
                class="flex items-center w-full gap-2 py-1 rounded-md"
                :class="
                  collapsed
                    ? 'flex-col justify-center'
                    : 'justify-between px-1 bg-elevated/60'
                "
              >
                <div v-if="!collapsed" class="flex items-center gap-2 min-w-0">
                  <UIcon
                    name="i-heroicons-computer-desktop"
                    class="size-4 text-primary shrink-0"
                  />
                  <div class="min-w-0">
                    <p class="text-xs font-medium text-highlighted truncate">
                      {{ deviceName }}
                    </p>
                    <p class="text-[10px] text-muted truncate">
                      {{ activeProvider }}
                    </p>
                  </div>
                </div>
                <UColorModeButton size="lg" />
              </div>
            </template>
          </UDashboardSidebar>

          <RouterView />
        </UDashboardGroup>
        <LockScreen v-if="locked" :biometric="lockStatus?.biometric ?? false" />
      </div>
    </UContextMenu>
  </UApp>
</template>
