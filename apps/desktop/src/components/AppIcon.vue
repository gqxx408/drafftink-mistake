<script setup lang="ts">
defineProps<{ name: string; size?: 'sm' | 'lg' | '' }>()
</script>

<template>
  <svg class="ico" :class="size" aria-hidden="true"><use :href="`#${name}`" /></svg>
</template>
