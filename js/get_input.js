document.addEventListener('keydown', (e) => {
  window.ipc.postMessage(e.code);
});
