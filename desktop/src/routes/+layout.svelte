<script lang="ts">
  // The fonts travel inside the program: the window never asks the internet.
  import "@fontsource-variable/archivo/standard.css";
  import "@fontsource/ibm-plex-sans/400.css";
  import "@fontsource/ibm-plex-sans/500.css";
  import "@fontsource/ibm-plex-mono/400.css";
  import "../app.css";

  let { children } = $props();
</script>

{@render children()}
