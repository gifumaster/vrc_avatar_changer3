<template>
  <AppDialog title="Import tags" @close="close">
    <div class="import-body">
      <p>一覧の全 {{ avatars.length }} 件が対象です。説明文の <code>Tags:</code> 行から、未登録のタグだけを追加します。</p>
      <dl>
        <dt>タグを抽出できたアバター</dt><dd>{{ plans.length }} 件</dd>
        <dt>更新するアバター</dt><dd>{{ changes.length }} 件</dd>
        <dt>追加タグ（延べ）</dt><dd>{{ count }} 個</dd>
        <dt>季節タグが競合するアバター</dt><dd>{{ conflicts }} 件</dd>
      </dl>
      <p v-if="conflicts">登録済みの季節を優先し、未登録なら最初の季節を使います。</p>
      <ul v-if="changes.length || conflicts">
        <li v-for="row in preview" :key="row.avatar.id">
          <strong>{{ row.avatar.name }}</strong>
          <span v-if="row.additions.length">追加　{{ row.additions.join("、") }}</span>
          <span v-if="row.conflicts.length" class="skip">除外　{{ row.conflicts.join("、") }}</span>
        </li>
      </ul>
      <p v-if="!changes.length">追加できるタグはありません。</p>
      <p v-if="error" role="alert" class="error-text">{{ error }}</p>
    </div>
    <footer class="dialog-actions">
      <button class="ghost-button" :disabled="busy" @click="close">Cancel</button>
      <button class="primary-button" :disabled="!changes.length || busy" @click="save">
        {{ busy ? "Importing…" : "Import tags" }}
      </button>
    </footer>
  </AppDialog>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import AppDialog from "./AppDialog.vue";
import { importAvatarTags, type AvatarCachePayload, type AvatarSummary } from "@/lib/commands";
import { planTagImport } from "@/lib/tagImport";

const props = defineProps<{ avatars: AvatarSummary[] }>();
const emit = defineEmits<{ close: []; saved: [payload: AvatarCachePayload, count: number] }>();
const busy = ref(false);
const error = ref("");
const plans = computed(() => props.avatars.map(avatar => ({
  avatar, ...planTagImport(avatar.description, avatar.tags),
})).filter(row => row.found));
const changes = computed(() => plans.value.filter(row => row.additions.length));
const preview = computed(() => plans.value.filter(row => row.additions.length || row.conflicts.length));
const conflicts = computed(() => plans.value.filter(row => row.conflicts.length).length);
const count = computed(() => changes.value.reduce((sum, row) => sum + row.additions.length, 0));

function close() {
  if (!busy.value) emit("close");
}

async function save() {
  if (busy.value || !changes.value.length) return;
  busy.value = true;
  error.value = "";
  const updates = changes.value.map(({ avatar, additions }) => ({
    id: avatar.id, description: avatar.description, tags: avatar.tags, additions,
  }));
  try {
    emit("saved", await importAvatarTags(updates), updates.length);
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>

<style scoped>
.import-body { padding: 16px 20px; max-height: 60vh; overflow-y: auto; }
p { margin: 4px 0 12px; line-height: 1.65; }
dl { display: grid; grid-template-columns: 1fr auto; gap: 8px; }
dd { margin: 0; text-align: right; font-variant-numeric: tabular-nums; font-weight: 600; }
ul { list-style: none; margin: 0; padding: 0; }
li { padding: 8px 0; border-top: 1px solid #dde3ea; overflow-wrap: anywhere; }
span { display: block; color: #0059ab; }
.skip { color: #8b4b14; }
</style>
