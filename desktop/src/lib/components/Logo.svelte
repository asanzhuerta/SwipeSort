<script lang="ts">
  let { size = 36 }: { size?: number } = $props();
</script>

<!-- The same drawing as branding/logo-mark.svg. -->
<svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
  <circle
    cx="32"
    cy="32"
    r="31"
    fill="#15130f"
    stroke="#29251f"
    stroke-width="2"
  />
  <g
    transform="translate(32 32) scale(.72) translate(-32 -31)"
    fill="none"
    stroke-width="5"
  >
    <path
      d="M12 44V13a4 4 0 0 1 4-4h9a4 4 0 0 1 4 4v31"
      transform="rotate(-10 20 46)"
      stroke="#f1e9dc"
    />
    <rect
      x="36"
      y="3.5"
      width="17.5"
      height="25"
      rx="4"
      transform="rotate(18 44 16)"
      stroke="#3ddbb0"
    />
    <rect x="5.5" y="44" width="53" height="15" rx="4" stroke="#f1e9dc" />
    <path d="M15 51.5h13" stroke="#f1e9dc" />
    <circle cx="47.5" cy="51.5" r="3.2" fill="#3ddbb0" />
  </g>
</svg>
