<template>
  <AppDialog v-if="open && props.avatar" title="Avatar details" wide @close="emit('close')">
    <div class="dialog-body-grid">
      <div class="dialog-side">
        <div class="dialog-image-wrap">
          <button
            class="favorite-button favorite-button-detail"
            :class="{ 'favorite-button-active': isFavorite }"
            type="button"
            :aria-label="isFavorite ? 'Remove from favorites' : 'Add to favorites'"
            @click="emit('toggle-favorite', props.avatar.id)"
          >
            <UiIcon name="star" />
          </button>
          <img
            v-if="thumbnailSrc"
            :src="thumbnailSrc"
            :alt="props.avatar.name"
            class="dialog-image"
            referrerpolicy="no-referrer"
          />
          <div v-else class="dialog-image dialog-image-empty">No thumbnail</div>
        </div>
        <div v-if="tagsEnabled && currentTags.length" class="assigned-tags">
          <p class="tag-section-title">Assigned tags ({{ currentTags.length }})</p>
          <div class="tag-pill-row">
            <button v-for="tag in currentTags" :key="tag" class="tag-pill" type="button"
              :disabled="savingTags" :aria-label="'Remove ' + tag" @click="saveTags(removeTag(avatarTags, tag))">
              {{ tag }} <span aria-hidden="true">×</span>
            </button>
          </div>
        </div>
      </div>
      <div class="dialog-body">
        <div class="dialog-summary">
          <h3>{{ props.avatar.name }}</h3>
          <p class="dialog-description">{{ props.avatar.description || "No description" }}</p>
        </div>
        <section v-if="tagsEnabled" class="tag-editor">
          <div v-if="tagImport.found" class="tag-import">
            <div class="tag-candidate-header">
              <span class="tag-section-title">From Description</span>
              <button v-if="tagImport.additions.length" class="ghost-button" type="button"
                :disabled="savingTags" @click="saveTags([...avatarTags, ...tagImport.additions])">
                Import tags ({{ tagImport.additions.length }})
              </button>
            </div>
            <div class="tag-status">
              {{ tagImport.additions.length ? "追加候補　" + tagImport.additions.join("、") : "追加できるタグはありません" }}
            </div>
            <div v-if="tagImport.conflicts.length" class="tag-status">季節の競合で除外　{{ tagImport.conflicts.join("、") }}</div>
          </div>
          <fieldset class="season-options" :disabled="savingTags">
            <legend class="tag-section-title">Season</legend>
            <label v-for="season in [null, ...SEASON_TAGS]" :key="season ?? 'none'">
              <input type="radio" name="season" :checked="selected.seasonTag === season"
                @change="saveTags(setSeasonTag(avatarTags, season))" />
              {{ season ?? "None" }}
            </label>
          </fieldset>
          <div>
            <div class="tag-candidate-header">
              <label for="tag-query" class="tag-section-title">Tags</label>
              <span class="tag-status" role="status">{{ savingTags ? "Saving…" : "Auto-save" }}</span>
            </div>
            <div class="tag-editor-row">
              <div class="tag-search">
                <UiIcon name="search" />
                <input id="tag-query" v-model="draftTag" type="search" placeholder="Find or create a tag"
                  @keydown.enter="onTagEnter" @keydown.esc="clearSearch" />
              </div>
              <button type="button" class="primary-button" :disabled="savingTags || !canAdd" @click="addDraft">
                {{ alreadyAdded ? "Added" : existingTag ? "Add" : "Create" }}
              </button>
            </div>
            <div v-if="matches.length" class="tag-cloud">
              <button v-for="tag in matches" :key="tag" type="button" class="tag-choice"
                :aria-pressed="selected.multiTags.includes(tag)" :disabled="savingTags"
                @click="toggleTag(tag)">
                <UiIcon name="check" />{{ tag }}
              </button>
            </div>
            <p v-else class="tag-status">{{ draftTag.trim() ? "No matching tags" : "Type a name to create your first tag." }}</p>
          </div>
        </section>
      </div>
    </div>

    <div class="dialog-actions">
      <div class="dialog-actions-group">
        <button class="ghost-button dialog-link" type="button" @click="handleOpenVrchat">
          VRChat
        </button>
        <button class="ghost-button" type="button" :disabled="uploadBusy || busy" @click="openImagePicker">
          {{ uploadBusy ? "アップロード中..." : "サムネイル画像を変更" }}
        </button>
        <button class="ghost-button" type="button" :disabled="busy" @click="handleRefreshAvatar">
          {{ busy ? "更新中..." : "サムネイル更新" }}
        </button>
        <button
          class="ghost-button danger-button"
          type="button"
          :disabled="uploadBusy || busy"
          @click="handleRemoveAvatar"
        >
          リストから削除
        </button>
      </div>
      <button class="primary-button" type="button" @click="emit('switch-avatar', props.avatar.id)">
        Switch
      </button>
    </div>

    <p v-if="errorMessage" class="error-text dialog-error">{{ errorMessage }}</p>
    <input
      ref="imageInputRef"
      type="file"
      accept="image/*"
      hidden
      @change="handleImageSelected"
    />
  </AppDialog>
</template>

<script setup lang="ts">
import AppDialog from "./AppDialog.vue";
import UiIcon from "./UiIcon.vue";
import { planTagImport } from "@/lib/tagImport";
import { computed, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";

import { openExternalUrl, refreshAvatarDetail, uploadAvatarImage } from "@/lib/commands";
import { extractBase64Payload, processAvatarImageFile } from "@/lib/avatarImage";
import { formatAvatarUploadError } from "@/lib/avatarUploadErrors";
import { SEASON_TAGS, addMultiTag, removeTag, setSeasonTag, splitTags, searchTags } from "@/lib/tags";
import type { AvatarCachePayload, AvatarSummary } from "@/lib/commands";

const props = defineProps<{
  open: boolean;
  avatar: AvatarSummary | null;
  tagsEnabled: boolean;
  savingTags: boolean;
  tagSuggestions: string[];
  isFavorite: boolean;
}>();

const emit = defineEmits<{
  close: [];
  "switch-avatar": [avatarId: string];
  "save-tags": [payload: { avatarId: string; tags: string[] }];
  "refresh-avatar": [payload: AvatarCachePayload];
  "remove-avatar": [avatarId: string];
  "toggle-favorite": [avatarId: string];
  notify: [payload: { message: string; tone: "success" | "error" | "info" }];
}>();

const draftTag = ref("");
const busy = ref(false);
const uploadBusy = ref(false);
const errorMessage = ref("");
const imageInputRef = ref<HTMLInputElement | null>(null);
const avatarTags = computed(() => props.avatar?.tags ?? []);
const tagImport = computed(() => planTagImport(props.avatar?.description ?? "", avatarTags.value));

const thumbnailSrc = computed(() => {
  if (!props.avatar) {
    return null;
  }

  if (props.avatar.thumbnailPath) {
    const version = props.avatar.thumbnailVersion ?? 0;
    return `${convertFileSrc(props.avatar.thumbnailPath)}?v=${version}`;
  }

  return props.avatar.thumbnailUrl;
});

const vrchatUrl = computed(() => {
  if (!props.avatar) {
    return "#";
  }

  return `https://vrchat.com/home/avatar/${props.avatar.id}`;
});

const selected = computed(() => splitTags(avatarTags.value));
const currentTags = computed(() => {
  const { seasonTag, multiTags } = selected.value;
  return seasonTag ? [seasonTag, ...multiTags] : multiTags;
});
const search = computed(() => searchTags(props.tagSuggestions, draftTag.value));
const matches = computed(() => search.value.matches);
const existingTag = computed(() => search.value.exact);
const alreadyAdded = computed(() => currentTags.value.includes(existingTag.value ?? ""));
const canAdd = computed(() => !!draftTag.value.trim() && !alreadyAdded.value);

watch(
  [() => props.open, () => props.avatar?.id],
  () => {
    resetEditorState();
  },
  { immediate: true },
);

async function handleOpenVrchat() {
  if (!props.avatar) {
    return;
  }

  await openExternalUrl(vrchatUrl.value);
}

async function handleRefreshAvatar() {
  if (!props.avatar || busy.value) {
    return;
  }

  busy.value = true;
  errorMessage.value = "";

  try {
    emit("refresh-avatar", await refreshAvatarDetail(props.avatar.id));
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : "Failed to refresh avatar.";
  } finally {
    busy.value = false;
  }
}

function handleRemoveAvatar() {
  if (!props.avatar || uploadBusy.value || busy.value) {
    return;
  }

  emit("remove-avatar", props.avatar.id);
}

function openImagePicker() {
  if (!props.avatar || uploadBusy.value) {
    return;
  }

  imageInputRef.value?.click();
}

async function handleImageSelected(event: Event) {
  const target = event.target as HTMLInputElement;
  const [file] = Array.from(target.files ?? []);
  target.value = "";

  if (!props.avatar || !file) {
    return;
  }

  uploadBusy.value = true;
  errorMessage.value = "";

  try {
    const processedImage = await processAvatarImageFile(file);
    const payload = await uploadAvatarImage({
      avatarId: props.avatar.id,
      imageBase64: extractBase64Payload(processedImage),
    });
    emit("refresh-avatar", payload);
    emit("notify", {
      message: "サムネイル画像を更新しました。反映まで少し時間がかかる場合があります。",
      tone: "success",
    });
  } catch (error) {
    errorMessage.value = formatAvatarUploadError(error);
    emit("notify", {
      message: errorMessage.value,
      tone: "error",
    });
  } finally {
    uploadBusy.value = false;
  }
}

function saveTags(tags: string[]) {
  if (!props.avatar || props.savingTags) return;
  emit("save-tags", { avatarId: props.avatar.id, tags });
}

function toggleTag(tag: string) {
  const tags = avatarTags.value;
  saveTags(selected.value.multiTags.includes(tag) ? removeTag(tags, tag) : addMultiTag(tags, tag));
}

function addDraft() {
  if (!canAdd.value || props.savingTags) return;
  saveTags(addMultiTag(avatarTags.value, existingTag.value ?? draftTag.value));
  draftTag.value = "";
}

function onTagEnter(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229) return;
  event.preventDefault();
  addDraft();
}

function clearSearch(event: KeyboardEvent) {
  if (draftTag.value || event.isComposing) event.stopPropagation();
  if (!event.isComposing) draftTag.value = "";
}

function resetEditorState() {
  draftTag.value = "";
  errorMessage.value = "";
  if (imageInputRef.value) {
    imageInputRef.value.value = "";
  }
}
</script>
