<template>
  <Teleport to="body">
    <div class="dialog-backdrop" @click.self="emit('close')" @keydown.esc.stop="emit('close')">
      <section class="dialog-card" :class="{ wide }" role="dialog" aria-modal="true" :aria-label="title">
        <header class="dialog-heading">
          <h2>{{ title }}</h2>
          <button ref="closeButton" type="button" aria-label="Close" @click="emit('close')">×</button>
        </header>
        <slot />
      </section>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";

defineProps<{ title: string; wide?: boolean }>();
const emit = defineEmits<{ close: [] }>();
const closeButton = ref<HTMLButtonElement>();
const previousFocus = document.activeElement;
onMounted(() => closeButton.value?.focus({ preventScroll: true }));
onUnmounted(() => {
  if (previousFocus instanceof HTMLElement) previousFocus.focus({ preventScroll: true });
});
</script>
