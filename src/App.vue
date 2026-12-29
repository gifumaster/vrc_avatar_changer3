<template>
  <div class="app-shell">
    <div v-if="fetchStatusText || thumbnailStatusText || toastMessage" class="floating-status-stack" aria-live="polite" aria-atomic="true">
      <div v-if="fetchStatusText" class="floating-status">
        <span class="fetch-spinner" aria-hidden="true"></span>
        <span>{{ fetchStatusText }}</span>
      </div>
      <div v-if="thumbnailStatusText" class="floating-status">
        <span class="fetch-spinner" aria-hidden="true"></span>
        <span>{{ thumbnailStatusText }}</span>
      </div>
      <div v-if="toastMessage" class="floating-status floating-status-toast" :data-tone="toastTone">
        <span class="toast-indicator" aria-hidden="true"></span>
        <span>{{ toastMessage }}</span>
      </div>
    </div>
    <main class="layout" :inert="fetchConfirmOpen || eyeHeightDialogOpen || !!selectedAvatar">
      <section class="panel-wide main-shell">
        <SearchToolbar
          :authenticated="showAvatarBrowser"
          v-model:favorites="favoritesOnly"
          :count="showAvatarBrowser ? filteredAvatars.length : 0"
          @settings="sidebarOpen = true"
          v-model:query="searchQuery"
          :saved-search-terms="savedSearchTerms"
          :active-search-terms="activeSearchTerms"
          :show-tags="uiSettings.tagsEnabled"
          :tag-source="tagSource"
          :untagged="untagged"
          :unknown-count="unknownCount"
          @set-source="setTagSource"
          @toggle-untagged="toggleUntagged"
          :multi-tags="availableMultiTags"
          :active-multi-tags="activeMultiTags"
          :multi-tag-mode="multiTagMode"
          @add-search-term="handleAddSearchTerm"
          @toggle-search-term="handleToggleSearchTerm"
          @remove-search-term="handleRemoveSearchTerm"
          @toggle-multi-tag="handleToggleMultiTag"
          @set-multi-tag-mode="handleSetMultiTagMode"
        >
          <button :disabled="!showAvatarBrowser || !filteredAvatars.length" @click="handleRandomAvatar">
            <UiIcon name="dice" /> Random
          </button>
          <button :disabled="!showAvatarBrowser" @click="eyeHeightDialogOpen = true">
            <UiIcon name="eye" /> Eye Height
          </button>
          <button :disabled="!showAvatarBrowser || isFetching" @click="handleQuickRefresh">
            <UiIcon name="refresh" /> Refresh latest {{ uiSettings.latestFetchCount }}
          </button>
          <button :disabled="!showAvatarBrowser || isFetching" @click="fetchConfirmOpen = true">Fetch all</button>
        </SearchToolbar>
        <div v-if="!showAvatarBrowser" class="empty-library">
          <h2>Sign in to browse your VRChat avatars</h2>
          <button class="primary-button" @click="sidebarOpen = true">Sign in</button>
        </div>
        <p v-else-if="!filteredAvatars.length" class="empty-library">
          {{ isFetching ? "Loading avatars…" : avatars.length ? "No matching avatars" : "Use Fetch all to load your avatars." }}
        </p>
        <AvatarGrid
          v-else
          :avatars="filteredAvatars"
          :show-tags="uiSettings.tagsEnabled"
          :show-switch-button="uiSettings.switchButtonsEnabled"
          :favorite-avatar-ids="favoriteAvatarIds"
          @select-avatar="selectedAvatarId = $event"
          @switch-avatar="handleSwitchAvatar"
          @toggle-favorite="toggleFavoriteAvatar"
          @visible-avatar-ids="visibleAvatarIds = $event"
        />
        <AvatarDialog
          :open="selectedAvatar !== null"
          :avatar="selectedAvatar"
          :tags-enabled="uiSettings.tagsEnabled"
          :tag-suggestions="availableTagSuggestions"
          :saving-tags="savingTags"
          :is-favorite="selectedAvatar ? favoriteAvatarIdSet.has(selectedAvatar.id) : false"
          @close="selectedAvatarId = null"
          @notify="showToast($event.message, $event.tone)"
          @refresh-avatar="applyAvatarPayload"
          @remove-avatar="handleRemoveAvatar"
          @save-tags="handleSaveTags"
          @switch-avatar="handleDialogSwitchAvatar"
          @toggle-favorite="toggleFavoriteAvatar"
        />
        <AppDialog v-if="fetchConfirmOpen" title="Fetch all avatars?" @close="fetchConfirmOpen = false">
          <p class="fetch-confirm">VRChat からすべてのアバターを取得します。件数によっては時間がかかります。続けますか？</p>
          <footer class="dialog-actions">
            <button class="ghost-button" @click="fetchConfirmOpen = false">Cancel</button>
            <button class="primary-button" :disabled="isFetching || !showAvatarBrowser" @click="handleRefresh">Fetch all</button>
          </footer>
        </AppDialog>
        <EyeHeightDialog :open="eyeHeightDialogOpen" @close="eyeHeightDialogOpen = false" @send="handleDialogSetEyeHeight" />
      </section>

      <aside :inert="!sidebarOpen" class="sidebar-panel" :class="{ 'sidebar-panel-open': sidebarOpen }">
        <header class="sidebar-header">
          <h2>Settings</h2>
          <button type="button" aria-label="Close settings" @click="sidebarOpen = false">×</button>
        </header>
        <section class="sidebar">
          <LoginCard
            :session="sessionState"
            @signed-in="handleSignedIn"
            @pending-two-factor="markPendingTwoFactor"
            @cleared="refreshSession"
          />
          <div v-if="showAvatarBrowser" class="row favorite-count">
            <UiIcon name="star" /> Favorites
            <span>{{ favoriteAvatarCount }} / {{ MAX_FAVORITE_AVATAR_COUNT }}</span>
          </div>
          <SettingsCard :switch-settings="switchSettings" :ui="uiSettings" @save="handleSaveSettings" />
        </section>
        <footer class="settings-footer">
          <p v-if="settingsMessage" role="alert" class="error-text">{{ settingsMessage }}</p>
          <button class="primary-button" form="avatar-settings" :disabled="savingSettings">
            {{ savingSettings ? "Saving…" : "Save settings" }}
          </button>
        </footer>
      </aside>
    </main>
  </div>
</template>

<script setup lang="ts">
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

import { createAvatarSearch, uniqueAvatars } from "@/lib/avatarSearch";
import UiIcon from "@/components/UiIcon.vue";
import AvatarGrid from "@/components/AvatarGrid.vue";
import AvatarDialog from "@/components/AvatarDialog.vue";
import AppDialog from "@/components/AppDialog.vue";
import EyeHeightDialog from "@/components/EyeHeightDialog.vue";
import LoginCard from "@/components/LoginCard.vue";
import SearchToolbar from "@/components/SearchToolbar.vue";
import SettingsCard from "@/components/SettingsCard.vue";
import {
  cacheAvatarThumbnails,
  clearSavedSession,
  loadCachedAvatarList,
  pollAvatarInbox,
  loadSwitchSettings,
  refreshLatestAvatarPage,
  refreshAvatarList,
  removeCachedAvatar,
  saveAvatarTags,
  saveSwitchSettings,
  setAvatarEyeHeight,
  switchAvatar,
  verifySession,
} from "@/lib/commands";
import type { AvatarCachePayload, AvatarSummary } from "@/lib/commands";
import { type MultiTagMode, type TagSource, splitTags, withSyncedTags } from "@/lib/tags";
import type { AvatarSwitchState, CacheState, SessionState, UiSettings } from "@/types";

const avatars = ref<AvatarSummary[]>([]);
const favoritesOnly = ref(false);
const searchQuery = ref("");
const savedSearchTerms = ref<string[]>([]);
const activeSearchTerms = ref<string[]>([]);
const activeMultiTags = ref<string[]>([]);
const tagSource = ref<TagSource>("all");
const untagged = ref(false);
const multiTagMode = ref<MultiTagMode>("all");
const sidebarOpen = ref(false);
const savingTags = ref(false);
const savingSettings = ref(false);
const selectedAvatarId = ref<string | null>(null);
const fetchConfirmOpen = ref(false);
const eyeHeightDialogOpen = ref(false);
const SEARCH_TERMS_STORAGE_KEY = "avatar-changer.search-terms";
const UI_SETTINGS_STORAGE_KEY = "avatar-changer.ui-settings";
const FAVORITE_AVATAR_IDS_STORAGE_KEY = "avatar-changer.favorite-avatar-ids";
const MAX_FAVORITE_AVATAR_COUNT = 100;

const sessionState = ref<SessionState>({
  status: "signed_out",
  username: null,
  twoFactorRequired: false,
});

const cacheState = ref<CacheState>({
  itemCount: 0,
  lastSyncedAt: null,
});

const switchSettings = ref<AvatarSwitchState>({
  method: "osc",
  osc: {
    enabled: true,
    host: "127.0.0.1",
    port: 9000,
  },
});
const uiSettings = ref<UiSettings>({
  tagsEnabled: false,
  switchButtonsEnabled: false,
  latestFetchCount: 20,
});
const toastMessage = ref("");
const toastTone = ref<"info" | "success" | "error">("info");
const settingsMessage = ref("");
const isFetching = ref(false);
const fetchMode = ref<"latest" | "full" | null>(null);
const fetchProgress = ref<{ phase: "avatars" | "thumbnails"; fetched: number; total: number | null } | null>(null);
let unlistenFetchProgress: UnlistenFn | null = null;
let toastTimeout: number | null = null;
const thumbnailCacheInFlight = ref(false);
const pendingThumbnailAvatarIds = ref<string[]>([]);
const visibleAvatarIds = ref<string[]>([]);
const favoriteAvatarIds = ref<string[]>([]);

function createSignedOutSession(): SessionState {
  return {
    status: "signed_out",
    username: null,
    twoFactorRequired: false,
  };
}

function resetAvatarState() {
  resetTagFilters();
  avatars.value = [];
  cacheState.value = {
    itemCount: 0,
    lastSyncedAt: null,
  };
  selectedAvatarId.value = null;
  visibleAvatarIds.value = [];
  pendingThumbnailAvatarIds.value = [];
  thumbnailCacheInFlight.value = false;
}

function clearToast() {
  if (toastTimeout !== null) {
    window.clearTimeout(toastTimeout);
    toastTimeout = null;
  }

  toastMessage.value = "";
}

function showToast(message: string, tone: "info" | "success" | "error" = "info", duration = 3600) {
  clearToast();
  toastTone.value = tone;
  toastMessage.value = message;
  if (duration <= 0) {
    return;
  }

  toastTimeout = window.setTimeout(() => {
    toastMessage.value = "";
    toastTimeout = null;
  }, duration);
}

function isUnauthorizedError(error: unknown) {
  if (typeof error === "string") {
    return error.includes("unauthorized") || error.includes("401");
  }

  if (error instanceof Error) {
    return error.message.includes("unauthorized") || error.message.includes("401");
  }

  return false;
}

async function signOutExpiredSession() {
  try {
    await clearSavedSession();
  } catch {
  } finally {
    sessionState.value = createSignedOutSession();
  }
}

const library = computed(() => withSyncedTags(avatars.value, tagSource.value));
const unknownCount = computed(() => library.value.filter(avatar => !avatar.tagsKnown).length);

const filteredAvatars = computed(() => {
  const matchesSearch = createAvatarSearch(searchQuery.value, activeSearchTerms.value);
  return library.value
    .filter((avatar) => {
      if (favoritesOnly.value && !favoriteAvatarIdSet.value.has(avatar.id)) return false;
      if (!matchesSearch(avatar)) return false;
      if (untagged.value) return avatar.tagsKnown && avatar.tags.length === 0;
      const filterTags = avatar.tags;
      const matchesMulti =
        activeMultiTags.value.length === 0 ||
        (multiTagMode.value === "all"
          ? activeMultiTags.value.every((tag) => filterTags.includes(tag))
          : activeMultiTags.value.some((tag) => filterTags.includes(tag)));
      return matchesMulti;
    });
});

const favoriteAvatarIdSet = computed(() => new Set(favoriteAvatarIds.value));
const favoriteAvatarCount = computed(() => favoriteAvatarIds.value.length);

const availableMultiTags = computed(() => {
  return [...new Set([...library.value.flatMap((avatar) => avatar.tags), ...activeMultiTags.value])].sort(
    (left, right) => left.localeCompare(right),
  );
});

const availableTagSuggestions = computed(() => {
  return [...new Set(avatars.value.flatMap((avatar) => splitTags(avatar.tags).multiTags))].sort((left, right) =>
    left.localeCompare(right),
  );
});

const selectedAvatar = computed(() => {
  if (!selectedAvatarId.value) {
    return null;
  }

  return avatars.value.find((avatar) => avatar.id === selectedAvatarId.value) ?? null;
});

const fetchStatusText = computed(() => {
  if (fetchMode.value === "latest") {
    return `Fetching the latest ${uiSettings.value.latestFetchCount} avatars...`;
  }

  if (fetchMode.value !== "full") {
    return "";
  }

  if (fetchProgress.value?.total != null) {
    return `Fetching avatars... ${fetchProgress.value.fetched} / ${fetchProgress.value.total}`;
  }

  if ((fetchProgress.value?.fetched ?? 0) > 0) {
    return `Fetching avatars... ${fetchProgress.value?.fetched} fetched`;
  }

  return "Fetching all avatars...";
});

const thumbnailStatusText = computed(() => {
  if (fetchProgress.value?.phase !== "thumbnails") {
    return "";
  }

  if (fetchProgress.value.total != null) {
    return isFetching.value
      ? `Refreshing latest thumbnails... ${fetchProgress.value.fetched} / ${fetchProgress.value.total}`
      : `Caching visible thumbnails... ${fetchProgress.value.fetched} / ${fetchProgress.value.total}`;
  }

  return isFetching.value ? "Refreshing latest thumbnails..." : "Caching visible thumbnails...";
});

const showAvatarBrowser = computed(() => sessionState.value.status === "authenticated");



const prioritizedThumbnailAvatarIds = computed(() => {
  const ids = visibleAvatarIds.value.filter((avatarId) => {
    const avatar = filteredAvatars.value.find((item) => item.id === avatarId);
    return avatar && !avatar.thumbnailPath;
  });

  if (selectedAvatar.value && !selectedAvatar.value.thumbnailPath && !ids.includes(selectedAvatar.value.id)) {
    ids.unshift(selectedAvatar.value.id);
  }

  return ids;
});

async function loadAvatars() {
  if (sessionState.value.status !== "authenticated") {
    return;
  }

  try {
    applyAvatarPayload(await refreshAvatarList());
  } catch (error) {
    if (isUnauthorizedError(error)) {
      await signOutExpiredSession();
    } else {
      showToast(String(error), "error", 6500);
    }
  }
}

function applyAvatarPayload(payload: AvatarCachePayload) {
  avatars.value = uniqueAvatars(payload.avatars);
  cacheState.value = {
    itemCount: avatars.value.length,
    lastSyncedAt: payload.lastSyncedAt,
  };
}

async function processThumbnailCacheQueue() {
  if (thumbnailCacheInFlight.value || pendingThumbnailAvatarIds.value.length === 0) {
    return;
  }

  thumbnailCacheInFlight.value = true;

  try {
    while (pendingThumbnailAvatarIds.value.length > 0) {
      const avatarIds = [...pendingThumbnailAvatarIds.value];
      pendingThumbnailAvatarIds.value = [];
      applyAvatarPayload(await cacheAvatarThumbnails(avatarIds));
    }
  } catch {
  } finally {
    thumbnailCacheInFlight.value = false;
    if (fetchProgress.value?.phase === "thumbnails") {
      fetchProgress.value = null;
    }
  }
}

function queueThumbnailCaching(avatarIds: string[]) {
  if (sessionState.value.status !== "authenticated" || avatarIds.length === 0) {
    return;
  }

  const merged = new Set([...pendingThumbnailAvatarIds.value, ...avatarIds]);
  pendingThumbnailAvatarIds.value = [...merged];
  void processThumbnailCacheQueue();
}

async function loadCachedAvatarsForSession() {
  if (!showAvatarBrowser.value) {
    resetAvatarState();
    return;
  }

  try {
    const payload = await loadCachedAvatarList();
    if (payload.ownerUsername && payload.ownerUsername !== sessionState.value.username) {
      resetAvatarState();
      return;
    }

    applyAvatarPayload(payload);
  } catch {
    resetAvatarState();
  }
}

async function refreshSession() {
  try {
    sessionState.value = await verifySession();
  } catch {
    sessionState.value = createSignedOutSession();
  }

  if (!showAvatarBrowser.value) {
    resetAvatarState();
    return;
  }

  await loadCachedAvatarsForSession();
  void checkInbox();
}

function markPendingTwoFactor() {
  sessionState.value = {
    status: "pending_2fa",
    username: sessionState.value.username,
    twoFactorRequired: true,
  };
}

let inboxTimer: number | undefined;
let pollingInbox = false;

async function checkInbox() {
  const session = sessionState.value;
  if (pollingInbox || !showAvatarBrowser.value || !session.username || isFetching.value || savingTags.value) return;
  pollingInbox = true;
  try {
    const result = await pollAvatarInbox(session.username);
    if (!result || sessionState.value !== session || result.ownerUsername !== session.username) return;
    applyAvatarPayload(result);
    showToast("Avatar Thumbnail Studio からアバター情報を更新しました。", "success");
  } catch {
    // The native queue retains the notice and schedules the next attempt.
  } finally {
    pollingInbox = false;
  }
}

onMounted(() => {
  inboxTimer = window.setInterval(checkInbox, 10000);
  void listen<{ phase: "avatars" | "thumbnails"; fetched: number; total: number | null }>("avatar-fetch-progress", (event) => {
    fetchProgress.value = event.payload;
    if (
      event.payload.phase === "thumbnails" &&
      event.payload.total != null &&
      event.payload.fetched >= event.payload.total
    ) {
      window.setTimeout(() => {
        if (
          fetchProgress.value?.phase === "thumbnails" &&
          fetchProgress.value.total != null &&
          fetchProgress.value.fetched >= fetchProgress.value.total
        ) {
          fetchProgress.value = null;
        }
      }, 600);
    }
  }).then((unlisten) => {
    unlistenFetchProgress = unlisten;
  });
  try {
    const storedTerms = window.localStorage.getItem(SEARCH_TERMS_STORAGE_KEY);
    savedSearchTerms.value = storedTerms ? JSON.parse(storedTerms) : [];
  } catch {
    savedSearchTerms.value = [];
  }
  try {
    const storedUiSettings = window.localStorage.getItem(UI_SETTINGS_STORAGE_KEY);
    uiSettings.value = storedUiSettings ? { ...uiSettings.value, ...JSON.parse(storedUiSettings) } : uiSettings.value;
  } catch {
    uiSettings.value = {
      tagsEnabled: false,
      switchButtonsEnabled: false,
      latestFetchCount: 20,
    };
  }
  try {
    const storedFavoriteAvatarIds = window.localStorage.getItem(FAVORITE_AVATAR_IDS_STORAGE_KEY);
    favoriteAvatarIds.value = storedFavoriteAvatarIds ? JSON.parse(storedFavoriteAvatarIds).slice(0, MAX_FAVORITE_AVATAR_COUNT) : [];
  } catch {
    favoriteAvatarIds.value = [];
  }
  void loadSwitchSettings()
    .then((settings) => {
      switchSettings.value = settings;
    })
    .catch(() => {});
  void refreshSession();
});

onBeforeUnmount(() => {
  window.clearInterval(inboxTimer);
  clearToast();
  if (!unlistenFetchProgress) {
    return;
  }

  void unlistenFetchProgress();
  unlistenFetchProgress = null;
});

watch(
  savedSearchTerms,
  (terms) => {
    window.localStorage.setItem(SEARCH_TERMS_STORAGE_KEY, JSON.stringify(terms));
    activeSearchTerms.value = activeSearchTerms.value.filter((term) => terms.includes(term));
  },
  { deep: true },
);

watch(
  uiSettings,
  (nextUiSettings) => {
    window.localStorage.setItem(UI_SETTINGS_STORAGE_KEY, JSON.stringify(nextUiSettings));
    if (!nextUiSettings.tagsEnabled) {
      resetTagFilters();
    }
  },
  { deep: true },
);

watch(
  favoriteAvatarIds,
  (nextFavoriteAvatarIds) => {
    window.localStorage.setItem(FAVORITE_AVATAR_IDS_STORAGE_KEY, JSON.stringify(nextFavoriteAvatarIds));
  },
  { deep: true },
);

watch(
  prioritizedThumbnailAvatarIds,
  (avatarIds) => {
    queueThumbnailCaching(avatarIds);
  },
  { immediate: true },
);

async function handleRefresh() {
  fetchConfirmOpen.value = false;
  if (isFetching.value || !showAvatarBrowser.value) {
    return;
  }

  isFetching.value = true;
  fetchMode.value = "full";
  fetchProgress.value = {
    phase: "avatars",
    fetched: 0,
    total: null,
  };
  clearToast();

  try {
    await loadAvatars();
  } finally {
    isFetching.value = false;
    fetchMode.value = null;
    fetchProgress.value = null;
  }
}

async function handleQuickRefresh() {
  if (sessionState.value.status !== "authenticated" || isFetching.value) {
    return;
  }

  isFetching.value = true;
  fetchMode.value = "latest";
  fetchProgress.value = null;
  clearToast();

  try {
    applyAvatarPayload(await refreshLatestAvatarPage(uiSettings.value.latestFetchCount));
  } catch (error) {
    if (isUnauthorizedError(error)) {
      await signOutExpiredSession();
    } else {
      showToast(String(error), "error", 6500);
    }
  } finally {
    isFetching.value = false;
    fetchMode.value = null;
  }
}

async function handleSignedIn(cacheReset: boolean) {
  await refreshSession();
  if (cacheReset) {
    showToast("Signed in with a different account. Avatar list cache was reset.", "info");
  }
}

function handleRandomAvatar() {
  if (filteredAvatars.value.length === 0) {
    showToast("No avatars match the current search or tag filters.", "info");
    return;
  }

  const randomIndex = Math.floor(Math.random() * filteredAvatars.value.length);
  selectedAvatarId.value = filteredAvatars.value[randomIndex]?.id ?? null;
}

async function handleSaveTags(payload: { avatarId: string; tags: string[] }) {
  if (savingTags.value) return;
  savingTags.value = true;
  try {
    applyAvatarPayload(await saveAvatarTags(payload.avatarId, payload.tags));
  } catch {
    showToast("タグを保存できませんでした。もう一度お試しください。", "error");
  } finally {
    savingTags.value = false;
  }
}

function toggleFavoriteAvatar(avatarId: string) {
  if (favoriteAvatarIdSet.value.has(avatarId)) {
    favoriteAvatarIds.value = favoriteAvatarIds.value.filter((id) => id !== avatarId);
    return;
  }

  if (favoriteAvatarIds.value.length >= MAX_FAVORITE_AVATAR_COUNT) {
    showToast(`Favorites are limited to ${MAX_FAVORITE_AVATAR_COUNT} avatars.`, "info");
    return;
  }

  favoriteAvatarIds.value = [...favoriteAvatarIds.value, avatarId];
}

async function handleRemoveAvatar(avatarId: string) {
  try {
    applyAvatarPayload(await removeCachedAvatar(avatarId));
    favoriteAvatarIds.value = favoriteAvatarIds.value.filter((id) => id !== avatarId);
    visibleAvatarIds.value = visibleAvatarIds.value.filter((id) => id !== avatarId);
    pendingThumbnailAvatarIds.value = pendingThumbnailAvatarIds.value.filter((id) => id !== avatarId);
    selectedAvatarId.value = null;
    showToast("アバターをこのリストから削除しました。", "success");
  } catch (error) {
    showToast(error instanceof Error ? error.message : "リストからの削除に失敗しました。", "error", 4800);
  }
}

function resetTagFilters() {
  tagSource.value = "all";
  untagged.value = false;
  activeMultiTags.value = [];
}

function setTagSource(source: TagSource) {
  if (tagSource.value === source) return;
  tagSource.value = source;
  const available = new Set(library.value.flatMap(avatar => avatar.tags));
  activeMultiTags.value = activeMultiTags.value.filter(tag => available.has(tag));
}

function toggleUntagged() {
  activeMultiTags.value = [];
  untagged.value = !untagged.value;
}

function handleToggleMultiTag(tag: string) {
  untagged.value = false;
  activeMultiTags.value = activeMultiTags.value.includes(tag)
    ? activeMultiTags.value.filter((item) => item !== tag)
    : [...activeMultiTags.value, tag];
}

function handleSetMultiTagMode(mode: MultiTagMode) {
  multiTagMode.value = mode;
}

function handleAddSearchTerm(term: string) {
  const normalized = term.trim();
  if (normalized === "" || savedSearchTerms.value.includes(normalized)) {
    return;
  }

  savedSearchTerms.value = [...savedSearchTerms.value, normalized].sort((left, right) => left.localeCompare(right));
}

function handleToggleSearchTerm(term: string) {
  activeSearchTerms.value = activeSearchTerms.value.includes(term)
    ? activeSearchTerms.value.filter((item) => item !== term)
    : [...activeSearchTerms.value, term];
}

function handleRemoveSearchTerm(term: string) {
  savedSearchTerms.value = savedSearchTerms.value.filter((item) => item !== term);
}

async function handleSwitchAvatar(avatarId: string) {
  try {
    await switchAvatar(avatarId);
    showToast(
      switchSettings.value.method === "api"
        ? `Switched avatar via VRChat API: ${avatarId}`
        : `Sent /avatar/change for ${avatarId}`,
      "success",
    );
  } catch (error) {
    showToast(
      error instanceof Error
        ? error.message
        : switchSettings.value.method === "api"
          ? "Failed to switch avatar via VRChat API."
          : "Failed to send OSC message.",
      "error",
      4800,
    );
  }
}

async function handleDialogSwitchAvatar(avatarId: string) {
  await handleSwitchAvatar(avatarId);
  selectedAvatarId.value = null;
}

async function handleDialogSetEyeHeight(eyeHeightMeters: number) {
  try {
    await setAvatarEyeHeight(eyeHeightMeters);
    showToast(`Sent /avatar/eyeheight ${eyeHeightMeters.toFixed(2)}m`, "success");
  } catch (error) {
    showToast(
      error instanceof Error ? error.message : "Failed to send /avatar/eyeheight.",
      "error",
      4800,
    );
  }
}

async function handleSaveSettings(payload: { switchSettings: AvatarSwitchState; ui: UiSettings }) {
  if (savingSettings.value) return;
  savingSettings.value = true;
  settingsMessage.value = "";
  try {
    switchSettings.value = await saveSwitchSettings(payload.switchSettings);
    uiSettings.value = payload.ui;
    sidebarOpen.value = false;
  } catch (error) {
    settingsMessage.value = error instanceof Error ? error.message : "Failed to save switch settings.";
  } finally {
    savingSettings.value = false;
  }
}
</script>
