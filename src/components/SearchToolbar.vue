<template>
  <nav class="library-nav" aria-label="Avatar Changer">
    <div class="brand">
      <svg width="40" height="44" viewBox="0 0 40 44" aria-hidden="true">
        <path fill="#005bbb" d="M4 24 36 7v15L4 40z"/>
        <path fill="#30baff" d="M4 24 23 14l13 8L17 33z"/>
        <path fill="#0789fa" d="M17 3h19L17 18zM4 24l13 9-13 7z"/>
        <path fill="#004fa8" d="M17 3v15l12-9z"/>
      </svg>
      Avatar<br>Changer
    </div>
    <button :aria-pressed="!favorites" @click="emit('update:favorites', false)">
      <UiIcon name="box" /> Library
    </button>
    <button :aria-pressed="favorites" @click="emit('update:favorites', true)">
      <UiIcon name="star" /> Favorites
    </button>
    <details v-if="authenticated" open class="saved-list">
      <summary><UiIcon name="search" /> Saved searches</summary>
      <div v-for="term in savedSearchTerms" :key="term" class="term">
        <button :aria-pressed="activeSearchTerms.includes(term)" @click="emit('toggle-search-term', term)">
          <UiIcon :name="activeSearchTerms.includes(term) ? 'check' : 'search'" /> <span>{{ term }}</span>
        </button>
        <button :aria-label="'Remove ' + term" @click="emit('remove-search-term', term)">×</button>
      </div>
      <form class="term" @submit.prevent="handleAddSearchTerm">
        <input v-model="newSearchTerm" aria-label="New saved search" placeholder="Add search…">
        <button aria-label="Save search" :disabled="!newSearchTerm.trim()">+</button>
      </form>
    </details>
    <button class="settings-link" @click="emit('settings')"><UiIcon name="settings" /> Settings</button>
  </nav>
  <div class="command-bar">
    <slot />
    <button @click="emit('settings')"><UiIcon name="settings" /> Settings</button>
  </div>
  <header class="library-header">
    <h1>{{ favorites ? "Favorites" : "Library" }} ({{ count }})</h1>
    <label v-if="authenticated" class="library-search">
      <UiIcon name="search" />
      <input :value="query" type="search" aria-label="Search by name, description, or tags"
        placeholder="Search avatars…" @input="handleInput">
    </label>
  </header>
  <details v-if="authenticated && showTags && multiTags.length" class="library-tags">
    <summary>Tags {{ activeMultiTags.length ? '(' + activeMultiTags.length + ')' : '' }}</summary>
    <div v-if="showTags" class="filter-stack">
      <div class="filter-group">
        <div class="filter-group-header">
          <span class="filter-label">Match</span>
          <div class="mode-toggle">
            <button
              class="chip chip-small"
              :class="{ 'chip-active': multiTagMode === 'all' }"
              type="button"
              @click="emit('set-multi-tag-mode', 'all')"
            >
              All
            </button>
            <button
              class="chip chip-small"
              :class="{ 'chip-active': multiTagMode === 'any' }"
              type="button"
              @click="emit('set-multi-tag-mode', 'any')"
            >
              Any
            </button>
          </div>
        </div>
        <div v-if="multiTags.length > 0" class="chip-row">
          <button
            v-for="tag in multiTags"
            :key="tag"
            class="chip"
            :aria-pressed="activeMultiTags.includes(tag)"
            :class="{ 'chip-active': activeMultiTags.includes(tag) }"
            type="button"
            @click="emit('toggle-multi-tag', tag)"
          >
            <span v-if="activeMultiTags.includes(tag)" aria-hidden="true">✓ </span>{{ tag }}
          </button>
        </div>
        <p v-else class="muted">No multi tags available</p>
      </div>
    </div>
  </details>
</template>

<script setup lang="ts">
import UiIcon from "./UiIcon.vue";
import { ref } from "vue";

import type { MultiTagMode } from "@/lib/tags";

defineProps<{
  favorites: boolean;
  count: number;
  authenticated: boolean;
  query: string;
  savedSearchTerms: string[];
  activeSearchTerms: string[];
  showTags: boolean;
  multiTags: string[];
  activeMultiTags: string[];
  multiTagMode: MultiTagMode;
}>();

const emit = defineEmits<{
  settings: [];
  "update:favorites": [value: boolean];
  "update:query": [value: string];
  "add-search-term": [term: string];
  "toggle-search-term": [term: string];
  "remove-search-term": [term: string];
  "toggle-multi-tag": [tag: string];
  "set-multi-tag-mode": [mode: MultiTagMode];
}>();

const newSearchTerm = ref("");

function handleInput(event: Event) {
  const target = event.target as HTMLInputElement;
  emit("update:query", target.value);
}

function handleAddSearchTerm() {
  if (newSearchTerm.value === "") {
    return;
  }

  emit("add-search-term", newSearchTerm.value);
  newSearchTerm.value = "";
}
</script>
