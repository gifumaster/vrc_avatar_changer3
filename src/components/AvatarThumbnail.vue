<template>
  <template v-if="src">
    <img v-if="backdrop" :src="backdrop" alt="" class="thumbnail-backdrop" referrerpolicy="no-referrer" />
    <img :key="src" :src="src" :alt="alt" loading="lazy" decoding="async"
      referrerpolicy="no-referrer" @load="onLoad" />
  </template>
  <span v-else>No thumbnail yet</span>
</template>

<script setup lang="ts">
import { ref, watch } from "vue";

const props = defineProps<{ src: string | null; alt: string }>();
const backdrop = ref("");
watch(() => props.src, () => { backdrop.value = ""; });

function onLoad(event: Event) {
  const image = event.currentTarget as HTMLImageElement;
  if (image.naturalWidth * 3 !== image.naturalHeight * 4) {
    backdrop.value = image.currentSrc;
  }
}
</script>

<style scoped>
img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  pointer-events: none;
}

.thumbnail-backdrop {
  display: none;
  object-fit: cover;
  transform: scale(1.18);
  filter: blur(12px) brightness(.84);
}

.near-viewport .thumbnail-backdrop {
  display: block;
}
</style>
