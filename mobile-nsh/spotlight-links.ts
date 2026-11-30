export const routeLinks = `document.addEventListener("click", function(event) {
  const link = event.target.closest && event.target.closest("a[href]");
  if (!event.isTrusted || !link) return;
  const url = new URL(link.href);
  if (url.protocol !== "https:" || !["www.pixiv.net","pixiv.net"].includes(url.host)) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  window.nsh.postMessage(url.href);
}, true);`;
